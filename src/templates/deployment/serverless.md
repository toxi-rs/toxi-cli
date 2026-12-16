## Docker (any platform)

```dockerfile
FROM rust:1.85-alpine AS builder
RUN apk add --no-cache musl-dev
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --target x86_64-unknown-linux-musl

FROM alpine:3.19
COPY --from=builder /app/target/x86_64-unknown-linux-musl/release/PROJECT_NAME /bootstrap
CMD ["/bootstrap"]
```

```bash
docker build -t PROJECT_NAME:latest .
docker run -e TOXI_SERVERLESS=1 -p 8080:8080 PROJECT_NAME:latest
```

## AWS Lambda

Uses the Lambda Custom Runtime API. Package as a container image:

```bash
# Build for Lambda's Amazon Linux
cargo build --release --target x86_64-unknown-linux-musl

# Create bootstrap zip (for zip-based Lambda, not container)
cp target/x86_64-unknown-linux-musl/release/PROJECT_NAME bootstrap
zip lambda.zip bootstrap
```

For container-based Lambda, use the Dockerfile in `infra/aws/` and push to ECR.

## Google Cloud Run

```dockerfile
FROM rust:1.85-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
COPY --from=builder /app/target/release/PROJECT_NAME /server
CMD ["/server"]
```

```bash
gcloud builds submit --tag gcr.io/PROJECT_ID/PROJECT_NAME
gcloud run deploy PROJECT_NAME --image gcr.io/PROJECT_ID/PROJECT_NAME --port 8080
```

## Cloudflare Workers

See `infra/cloudflare/wrangler.toml` and run:

```bash
npx wrangler deploy
```
