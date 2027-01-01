# E-ABSENSI backend+dashboard. Build dari root repo:
#   docker build -t e-absensi .
# Dashboard dibangun di stage node, backend Rust di stage cargo,
# runtime ramping tanpa toolchain.
FROM node:22-bookworm-slim AS dashboard
WORKDIR /build
COPY backend/package.json backend/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY backend/resources ./resources
COPY backend/vite.config.js ./
RUN npm run build

FROM rust:1-bookworm AS backend
WORKDIR /build
COPY backend/Cargo.toml backend/Cargo.lock ./
COPY backend/src ./src
COPY backend/resources/views ./resources/views
RUN cargo build --release && strip target/release/e-absensi-backend

FROM debian:bookworm-slim
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends \
      ca-certificates curl sqlite3 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --home /opt/e-absensi --shell /usr/sbin/nologin eabsensi \
 && mkdir -p /opt/e-absensi/data/uploads /opt/e-absensi/data/selfies \
             /opt/e-absensi/public
WORKDIR /opt/e-absensi
COPY --from=backend /build/target/release/e-absensi-backend ./e-absensi-backend
COPY --from=dashboard /build/public/build ./public/build
COPY backend/resources/views ./resources/views
COPY docker/entrypoint.sh /entrypoint.sh
RUN chmod +x /entrypoint.sh && chown -R eabsensi:eabsensi /opt/e-absensi
USER eabsensi
EXPOSE 18082
HEALTHCHECK --interval=30s --timeout=5s --start-period=40s \
  CMD curl -fsS http://127.0.0.1:18082/api/health || exit 1
ENTRYPOINT ["/entrypoint.sh"]
