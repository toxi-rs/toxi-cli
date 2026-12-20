## AWS Lambda, container image

The project ships a `Dockerfile` that builds a static musl binary and lays it
down as the custom runtime's `bootstrap`.

```bash
docker build -t PROJECT_NAME .
```

Test the image before it leaves the machine. The base image carries AWS's own
runtime interface emulator, so this is the same protocol the real sandbox
speaks:

```bash
docker run --rm -p 9000:8080 PROJECT_NAME
curl -XPOST http://localhost:9000/2015-03-31/functions/function/invocations \
  -d '{"version":"2.0","rawPath":"/api/hello","requestContext":{"http":{"method":"GET"}}}'
```

Push it and point a function at it:

```bash
aws ecr get-login-password --region "$AWS_REGION" \
  | docker login --username AWS --password-stdin "$ACCOUNT.dkr.ecr.$AWS_REGION.amazonaws.com"
docker tag PROJECT_NAME "$ACCOUNT.dkr.ecr.$AWS_REGION.amazonaws.com/PROJECT_NAME:latest"
docker push "$ACCOUNT.dkr.ecr.$AWS_REGION.amazonaws.com/PROJECT_NAME:latest"
```

`infra/aws/` has Terraform for the function, the HTTP API in front of it and
the execution role.

## AWS Lambda, zip package

A zip deployment wants the binary named `bootstrap` at the root of the
archive, on the `provided.al2023` runtime.

```bash
cargo build --profile dist --target x86_64-unknown-linux-musl
cp target/x86_64-unknown-linux-musl/dist/PROJECT_NAME bootstrap
zip lambda.zip bootstrap
aws lambda update-function-code --function-name PROJECT_NAME --zip-file fileb://lambda.zip
```

For Graviton, build `aarch64-unknown-linux-musl` and set the function's
architecture to `arm64`.

## Handlers

One binary backs all three triggers. `TOXI_HANDLER` picks which one a given
function runs:

| `TOXI_HANDLER` | Trigger                                  |
|----------------|------------------------------------------|
| `api`          | API Gateway, Function URL, ALB           |
| `event`        | SQS, EventBridge, Kinesis, Kafka         |
| `cron`         | EventBridge Scheduler                    |

Three functions off one image, each with its own memory size and timeout.

## Cold start

The binary is paged in on every cold start, so size is latency. The `dist`
profile is what the Dockerfile builds: fat LTO, one codegen unit, symbols
stripped. Keep the Cargo features down to what the handlers import, and leave
work that the first request may not need out of the path before the first
poll of the runtime API.

## Google Cloud Run

Cloud Run runs a server, not a function, so it uses the local path: no
`AWS_LAMBDA_RUNTIME_API`, so `main` binds and serves.

```dockerfile
FROM rust:1-bookworm AS builder
WORKDIR /app
COPY . .
RUN cargo build --profile dist

FROM gcr.io/distroless/cc-debian12
COPY --from=builder /app/target/dist/PROJECT_NAME /server
ENV SERVER_HOST=0.0.0.0 SERVER_PORT=8080
CMD ["/server"]
```

```bash
gcloud builds submit --tag gcr.io/PROJECT_ID/PROJECT_NAME
gcloud run deploy PROJECT_NAME --image gcr.io/PROJECT_ID/PROJECT_NAME --port 8080
```
