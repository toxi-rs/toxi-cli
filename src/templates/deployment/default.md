## Docker

A static binary on a distroless base: around 12 MB, no shell, no package
manager, and an unprivileged uid.

```dockerfile
FROM rust:1-bookworm AS builder
RUN apt-get update \
 && apt-get install -y --no-install-recommends musl-tools \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-unknown-linux-musl
WORKDIR /build
COPY . .
RUN cargo build --profile dist --target x86_64-unknown-linux-musl \
 && cp target/x86_64-unknown-linux-musl/dist/PROJECT_NAME /build/server

FROM gcr.io/distroless/static-debian12:nonroot
COPY --from=builder /build/server /service
# The default bind is loopback, which answers nothing from outside the
# container.
ENV SERVER_HOST=0.0.0.0 SERVER_PORT=8080 TOXI_ENV=production
EXPOSE 8080
USER nonroot:nonroot
# ENTRYPOINT, not a shell wrapper: the server is pid 1 and SIGTERM
# reaches it, so the graceful shutdown it installs actually runs.
ENTRYPOINT ["/service"]
```

```bash
docker build -t PROJECT_NAME:latest .
docker run -p 8080:8080 PROJECT_NAME:latest
```

## AWS ECS / App Runner

1. Push the Docker image to Amazon ECR.
2. For **App Runner**: connect your ECR repo, set port 8080, configure environment variables in the console.
3. For **ECS/Fargate**: create a task definition with 256 MB memory, deploy as a service behind ALB.

## Google Cloud Run

```bash
gcloud builds submit --tag gcr.io/PROJECT_ID/PROJECT_NAME
gcloud run deploy PROJECT_NAME --image gcr.io/PROJECT_ID/PROJECT_NAME --port 8080
```

## Fly.io

```bash
fly launch --name PROJECT_NAME
fly deploy
```

## Kubernetes

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: PROJECT_NAME
spec:
  replicas: 2
  selector:
    matchLabels:
      app: PROJECT_NAME
  template:
    metadata:
      labels:
        app: PROJECT_NAME
    spec:
      terminationGracePeriodSeconds: 40
      securityContext:
        runAsNonRoot: true
        runAsUser: 65532
      containers:
      - name: server
        image: PROJECT_NAME:latest
        ports:
        - containerPort: 8080
        env:
        - name: SERVER_HOST
          value: "0.0.0.0"
        - name: TOXI_ENV
          value: "production"
        securityContext:
          allowPrivilegeEscalation: false
          readOnlyRootFilesystem: true
          capabilities:
            drop: [ALL]
        livenessProbe:
          httpGet: { path: /healthz, port: 8080 }
          periodSeconds: 10
        readinessProbe:
          httpGet: { path: /readyz, port: 8080 }
          periodSeconds: 2
---
apiVersion: v1
kind: Service
metadata:
  name: PROJECT_NAME
spec:
  selector:
    app: PROJECT_NAME
  ports:
  - port: 8080
```

### Rolling restarts without dropped requests

Three things have to line up, and any one of them missing shows up as a
handful of 502s on every deploy.

1. **Readiness fails first.** A SIGTERM handler flips readiness off the
   moment the signal lands, so the next probe takes this instance out of
   the Service.
2. **The listener outlives the probe.** `Server::drain_delay` keeps
   accepting for a few seconds after the signal. Without it the socket
   closes while the load balancer is still sending work, and what it sends
   is refused. Make it longer than `periodSeconds * failureThreshold`.
3. **The pod outlives the drain.** `terminationGracePeriodSeconds` has to
   exceed `drain_delay` plus `shutdown_timeout`, or Kubernetes sends
   SIGKILL partway through.

```rust
Server::new(service)
    .drain_delay(Duration::from_secs(5))
    .shutdown_timeout(Duration::from_secs(25))
    .listen(addr)
    .await
```

## Railway

```bash
railway login
railway init
# Set SERVER_HOST=0.0.0.0 and SERVER_PORT=8080 in Railway dashboard
railway up
```

## Manual VPS

```bash
cargo build --release
scp target/release/PROJECT_NAME user@host:/opt/PROJECT_NAME/server

# systemd service
cat > /etc/systemd/system/PROJECT_NAME.service << 'UNIT'
[Unit]
Description=PROJECT_NAME API server
After=network.target

[Service]
Type=simple
WorkingDirectory=/opt/PROJECT_NAME
ExecStart=/opt/PROJECT_NAME/server
Environment=SERVER_HOST=0.0.0.0
Environment=SERVER_PORT=8080
Restart=always

[Install]
WantedBy=multi-user.target
UNIT
systemctl enable PROJECT_NAME --now
```
