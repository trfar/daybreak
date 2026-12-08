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

# Runs in place, like the systemd setup in the README: topology.json and
# target/site are resolved relative to the working directory.
WORKDIR /opt/daybreak

# The shipped .env binds to 127.0.0.1 (safe default for bare metal). Inside a
# container the port must be reachable from outside, so bind to all interfaces;
# ENV wins over .env because dotenvy does not override existing variables.
ENV LEPTOS_SITE_ADDR="0.0.0.0:8080"

COPY --from=build /build/target/release/daybreak /opt/daybreak/daybreak
COPY --from=build /build/target/site /opt/daybreak/target/site
COPY --from=build /build/.env.example /opt/daybreak/.env

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s \
  CMD wget -qO- http://127.0.0.1:8080/healthz || exit 1

EXPOSE 8080
CMD ["daybreak"]
