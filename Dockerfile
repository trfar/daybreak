# Daybreak — build with rust:alpine, run with alpine.
#
#   docker build -t daybreak .
#   docker run -d --name daybreak \
#     -v daybreak:/opt/daybreak \
#     -p 8080:8080 daybreak
#
FROM rust:1.99.1-alpine AS build
RUN rustup target add wasm32-unknown-unknown \
 && cargo install cargo-leptos --version 0.3.11

WORKDIR /build
COPY . .
RUN cargo leptos build --release

FROM alpine:3.24
RUN apk add --no-cache iputils

# The binary goes on PATH so the bare CMD below resolves via $PATH; the site
# root is pinned by LEPTOS_SITE_ROOT so the working directory can stay on the
# data mount, where topology.json is written relative to (the layout the
# tested compose and systemd setups use). .env is optional in the app and the
# ENV below binds to all interfaces inside the container.
COPY --from=build /build/target/release/daybreak /usr/local/bin/daybreak
COPY --from=build /build/target/site /opt/daybreak/target/site

WORKDIR /data

ENV LEPTOS_SITE_ADDR="0.0.0.0:8080"
ENV LEPTOS_SITE_ROOT=/opt/daybreak/target/site

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s \
  CMD wget -qO- http://127.0.0.1:8080/healthz || exit 1

EXPOSE 8080
CMD ["daybreak"]
