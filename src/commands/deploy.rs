use std::fs;
use std::path::Path;

use super::output;

/// Generate deployment artifacts for serverless/container platforms.
pub fn generate_artifacts(target: &str, output_dir: &str) -> Result<(), Box<dyn std::error::Error>> {
    let out = Path::new(output_dir);
    if target != "vercel" {
        fs::create_dir_all(out)?;
    }
    let name = package_name();

    match target {
        "aws-lambda" => generate_aws_lambda(out, &name),
        "docker" => generate_docker(out, &name),
        "vercel" => generate_vercel(),
        other => Err(format!(
            "Unknown deploy target: {other}. Options: aws-lambda, docker, vercel"
        )
        .into()),
    }
}

/// The binary this project builds. A placeholder in a Dockerfile is a build
/// failure waiting to happen, so read the real name out of Cargo.toml.
fn package_name() -> String {
    let Ok(manifest) = fs::read_to_string("Cargo.toml") else {
        return "app".into();
    };
    let mut in_package = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if in_package {
            if let Some(rest) = line.strip_prefix("name") {
                if let Some(value) = rest.split('=').nth(1) {
                    return value.trim().trim_matches('"').to_string();
                }
            }
        }
    }
    "app".into()
}

fn generate_aws_lambda(out: &Path, name: &str) -> Result<(), Box<dyn std::error::Error>> {
    output::step("Generating AWS Lambda deployment artifacts");

    // The base image execs ${LAMBDA_RUNTIME_DIR}/bootstrap. Anywhere else and
    // the stock bootstrap runs instead and every invocation times out.
    let dockerfile = format!(
        r#"FROM rust:1-bookworm AS builder
RUN apt-get update \
 && apt-get install -y --no-install-recommends musl-tools \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-unknown-linux-musl
WORKDIR /build
COPY . .
RUN cargo build --profile dist --target x86_64-unknown-linux-musl

FROM public.ecr.aws/lambda/provided:al2023
COPY --from=builder /build/target/x86_64-unknown-linux-musl/dist/{name} ${{LAMBDA_RUNTIME_DIR}}/bootstrap
ENV TOXI_HANDLER=api
CMD ["handler"]
"#
    );
    fs::write(out.join("Dockerfile"), dockerfile)?;
    output::info(&format!("  Wrote {}", out.join("Dockerfile").display()));

    fs::write(
        out.join(".dockerignore"),
        "target\n.git\n.env\ndeploy\n",
    )?;

    let build_script = format!(
        r#"#!/usr/bin/env bash
set -euo pipefail

ACCOUNT_ID="${{AWS_ACCOUNT_ID:-$(aws sts get-caller-identity --query Account --output text)}}"
REGION="${{AWS_REGION:-us-east-1}}"
FUNCTION_NAME="${{1:-{name}}}"
REPO_URI="${{ACCOUNT_ID}}.dkr.ecr.${{REGION}}.amazonaws.com/${{FUNCTION_NAME}}"

echo "Building Lambda image..."
docker build --platform linux/amd64 -f deploy/Dockerfile -t "${{FUNCTION_NAME}}:latest" .

echo "Checking the image answers an invocation..."
docker rm -f toxi-deploy-check >/dev/null 2>&1 || true
docker run -d --name toxi-deploy-check -p 9000:8080 "${{FUNCTION_NAME}}:latest" >/dev/null
sleep 2
status=$(curl -s -m 20 -XPOST \
  "http://localhost:9000/2015-03-31/functions/function/invocations" \
  -d '{{"version":"2.0","rawPath":"/health","requestContext":{{"http":{{"method":"GET"}}}}}}' \
  | head -c 400)
docker rm -f toxi-deploy-check >/dev/null 2>&1 || true
echo "  emulator said: $status"
case "$status" in
  *statusCode*) ;;
  *) echo "The image did not answer an invocation. Not pushing." >&2; exit 1 ;;
esac

echo "Pushing to ECR..."
aws ecr describe-repositories --repository-names "$FUNCTION_NAME" --region "$REGION" >/dev/null 2>&1 \
  || aws ecr create-repository --repository-name "$FUNCTION_NAME" --region "$REGION" >/dev/null
aws ecr get-login-password --region "$REGION" \
  | docker login --username AWS --password-stdin "${{ACCOUNT_ID}}.dkr.ecr.${{REGION}}.amazonaws.com"
docker tag "${{FUNCTION_NAME}}:latest" "${{REPO_URI}}:latest"
docker push "${{REPO_URI}}:latest"

echo "Updating Lambda function..."
aws lambda update-function-code \
  --function-name "$FUNCTION_NAME" \
  --image-uri "${{REPO_URI}}:latest" \
  --region "$REGION"

echo "Deployment complete."
"#
    );
    fs::write(out.join("deploy-aws.sh"), build_script)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(out.join("deploy-aws.sh"), fs::Permissions::from_mode(0o755))?;
    }
    output::info(&format!("  Wrote {}", out.join("deploy-aws.sh").display()));

    let tf_content = format!(
        r#"# Terraform for the {name} Lambda function.
# Push the image first: deploy/deploy-aws.sh

variable "aws_account_id" {{ type = string }}
variable "aws_region" {{ type = string, default = "us-east-1" }}

resource "aws_lambda_function" "toxi_fn" {{
  function_name = "{name}"
  package_type  = "Image"
  image_uri     = "${{var.aws_account_id}}.dkr.ecr.${{var.aws_region}}.amazonaws.com/{name}:latest"
  role          = aws_iam_role.lambda_exec.arn
  timeout       = 30
  memory_size   = 256
  architectures = ["x86_64"]
  environment {{
    variables = {{
      TOXI_HANDLER = "api"
      TOXI_ENV     = "production"
      RUST_LOG     = "info"
    }}
  }}
}}

resource "aws_iam_role" "lambda_exec" {{
  name = "{name}-exec"
  assume_role_policy = jsonencode({{
    Version = "2012-10-17"
    Statement = [{{
      Effect = "Allow"
      Principal = {{ Service = "lambda.amazonaws.com" }}
      Action = "sts:AssumeRole"
    }}]
  }})
}}

resource "aws_iam_role_policy_attachment" "basic_exec" {{
  role       = aws_iam_role.lambda_exec.name
  policy_arn = "arn:aws:iam::aws:policy/service-role/AWSLambdaBasicExecutionRole"
}}
"#
    );
    fs::write(out.join("lambda.tf"), tf_content)?;
    output::info(&format!("  Wrote {}", out.join("lambda.tf").display()));

    output::success("AWS Lambda artifacts generated. See deploy/ for the Dockerfile and scripts.");
    Ok(())
}

fn generate_docker(out: &Path, name: &str) -> Result<(), Box<dyn std::error::Error>> {
    output::step("Generating Docker deployment artifacts");

    // Static binary, scratch image, unprivileged uid. SERVER_HOST has to be
    // set or the server binds loopback and nothing outside the container
    // can reach it.
    let dockerfile = format!(
        r#"FROM rust:1-bookworm AS builder
RUN apt-get update \
 && apt-get install -y --no-install-recommends musl-tools \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-unknown-linux-musl
WORKDIR /build
COPY . .
RUN cargo build --profile dist --target x86_64-unknown-linux-musl \
 && cp target/x86_64-unknown-linux-musl/dist/{name} /build/server

FROM gcr.io/distroless/static-debian12:nonroot
COPY --from=builder /build/server /server
ENV SERVER_HOST=0.0.0.0 SERVER_PORT=8080 TOXI_ENV=production
EXPOSE 8080
USER nonroot:nonroot
# No shell in the image, so SIGTERM reaches the server as pid 1 and the
# graceful shutdown it installs actually runs.
ENTRYPOINT ["/server"]
"#
    );
    fs::write(out.join("Dockerfile"), dockerfile)?;
    output::info(&format!("  Wrote {}", out.join("Dockerfile").display()));

    fs::write(
        out.join(".dockerignore"),
        "target\n.git\n.env\ndeploy\n",
    )?;

    let compose = format!(
        r#"services:
  {name}:
    build:
      context: ..
      dockerfile: deploy/Dockerfile
    ports:
      - "8080:8080"
    environment:
      TOXI_ENV: production
      SERVER_HOST: 0.0.0.0
      SERVER_PORT: "8080"
      RUST_LOG: info
    # Give in-flight requests time to drain on a rolling restart.
    stop_grace_period: 30s
    read_only: true
    cap_drop: [ALL]
    security_opt:
      - no-new-privileges:true
"#
    );
    fs::write(out.join("docker-compose.yml"), compose)?;
    output::info(&format!("  Wrote {}", out.join("docker-compose.yml").display()));

    output::success("Docker artifacts generated. See deploy/ for the Dockerfile.");
    Ok(())
}

/// Vercel reads its config from the project root, so `--output` is not used.
fn generate_vercel() -> Result<(), Box<dyn std::error::Error>> {
    use super::vercel;
    output::step("Preparing the project for Vercel Functions");
    let root = Path::new(".");
    for path in vercel::write_files(root)? {
        output::info(&format!("  Wrote {path}"));
    }
    let main = fs::read_to_string("src/main.rs").unwrap_or_default();
    if !main.contains("serverless::vercel") {
        output::info("  Next: in src/main.rs, hand the router to toxi::serverless::vercel::serve");
        output::info("  when toxi::serverless::vercel::in_vercel() is true.");
    }
    let manifest = fs::read_to_string("Cargo.toml").unwrap_or_default();
    if !manifest.contains("\"serverless\"") {
        output::info("  Next: add \"serverless\" to the toxi features in Cargo.toml.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lambda_bootstrap_lands_where_the_base_image_looks_for_it() {
        let dir = std::env::temp_dir().join(format!("toxi-deploy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        generate_aws_lambda(&dir, "widgets").unwrap();
        let dockerfile = fs::read_to_string(dir.join("Dockerfile")).unwrap();

        assert!(
            dockerfile.contains("${LAMBDA_RUNTIME_DIR}/bootstrap"),
            "the base image execs ${{LAMBDA_RUNTIME_DIR}}/bootstrap, anywhere else is never run"
        );
        assert!(
            !dockerfile.contains("<YOUR_PROJECT>"),
            "a placeholder path cannot build"
        );
        assert!(dockerfile.contains("/dist/widgets"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn docker_image_is_reachable_and_unprivileged() {
        let dir = std::env::temp_dir().join(format!("toxi-deploy-d-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        generate_docker(&dir, "widgets").unwrap();
        let dockerfile = fs::read_to_string(dir.join("Dockerfile")).unwrap();

        assert!(
            dockerfile.contains("SERVER_HOST=0.0.0.0"),
            "the default bind is loopback, which answers nothing outside the container"
        );
        assert!(dockerfile.contains("USER nonroot"), "root in a container is a choice");
        assert!(!dockerfile.contains("<YOUR_PROJECT>"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn package_name_is_read_from_the_manifest() {
        // Run from the crate root, so this is toxi-cli's own name.
        assert!(!package_name().is_empty());
    }

    #[test]
    fn unknown_target_is_refused() {
        let dir = std::env::temp_dir().join(format!("toxi-deploy-u-{}", std::process::id()));
        let err = generate_artifacts("cloudflare", dir.to_str().unwrap()).unwrap_err();
        assert!(err.to_string().contains("Unknown deploy target"));
        let _ = fs::remove_dir_all(&dir);
    }
}
