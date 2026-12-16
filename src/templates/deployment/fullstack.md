## Docker

```dockerfile
FROM rust:1.85-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY templates ./templates
COPY public ./public
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/PROJECT_NAME /app/server
COPY --from=builder /app/templates /app/templates
COPY --from=builder /app/public /app/public
WORKDIR /app
EXPOSE 8080
CMD ["/app/server"]
```

```bash
docker build -t PROJECT_NAME:latest .
docker run -p 8080:8080 -e SERVER_HOST=0.0.0.0 PROJECT_NAME:latest
```

## AWS ECS (Fargate)

1. Push the Docker image to Amazon ECR.
2. Create an ECS task definition (256 MB memory, 0.25 vCPU is sufficient for most Rust apps).
3. Deploy as an ECS service with Fargate launch type behind an Application Load Balancer.
4. Set environment variables in the task definition: `SERVER_HOST=0.0.0.0`, `TOXI_ENV=production`.

## Google Cloud Run

```bash
gcloud builds submit --tag gcr.io/PROJECT_ID/PROJECT_NAME
gcloud run deploy PROJECT_NAME --image gcr.io/PROJECT_ID/PROJECT_NAME --port 8080
```

## Fly.io

```bash
# Automatic Dockerfile detection
fly launch --name PROJECT_NAME
fly deploy
```

Or use a `fly.toml`:

```toml
app = "PROJECT_NAME"

[build]
  docker = "Dockerfile"

[[services]]
  internal_port = 8080
  protocol = "tcp"
  [[services.ports]]
    handlers = ["http"]
    port = 80
```

## Manual VPS (DigitalOcean, Hetzner, etc.)

```bash
# On your dev machine
cargo build --release
scp target/release/PROJECT_NAME user@host:/opt/PROJECT_NAME/server

# On the VPS — create a systemd service
cat > /etc/systemd/system/PROJECT_NAME.service << 'EOF'
[Unit]
Description=PROJECT_NAME Toxi server

[Service]
Type=simple
User=www-data
WorkingDirectory=/opt/PROJECT_NAME
ExecStart=/opt/PROJECT_NAME/server
Environment=SERVER_HOST=0.0.0.0
Environment=SERVER_PORT=8080
Restart=always

[Install]
WantedBy=multi-user.target
EOF

systemctl enable PROJECT_NAME --now
```
