# Daybreak — build with rust:alpine, run with alpine.
#
#   docker build -t daybreak .
#   docker run -d --name daybreak \
#     -e DB_PASSPHRASE="<real-key>" \
#     -v daybreak:/opt/daybreak \
#     -p 8080:8080 daybreak
#
# Notes:
# - A .env file must exist: main.rs calls dotenvy, which panics if none is
#   found. The image ships the .env.example contents, and any value you pass
#   with `docker run -e` takes precedence over it.
# - Set DB_PASSPHRASE before the first boot. Changing it later will not
#   decrypt an existing topology.db.
# - A fresh named volume at /opt/daybreak is seeded from the image on first
#   use (binary + target/site + .env), and topology.db persists inside it.
#   After upgrading the image, a seeded volume still holds the OLD binary —
#   recreate the volume (or re-copy the new files in) to pick up the update.

# Toolchain matches the one this project is developed with (rustc 1.99.1,
# cargo-leptos 0.3.11). build-base (gcc + musl-dev) is required because
# rusqlite's bundled-sqlcipher compiles from source.
FROM rust:1.99.1-alpine AS build
RUN apk add --no-cache build-base \
 && rustup target add wasm32-unknown-unknown \
 && cargo install cargo-leptos --version 0.3.11

WORKDIR /build
COPY . .
RUN cargo leptos build --release

FROM alpine:3.24
# ping(1) is used for machine liveness checks (with a TCP fallback)
RUN apk add --no-cache iputils

# Runs in place, like the systemd setup in the README: topology.db and
# target/site are resolved relative to the working directory.
WORKDIR /opt/daybreak
COPY --from=build /build/target/release/daybreak /opt/daybreak/daybreak
COPY --from=build /build/target/site /opt/daybreak/target/site
COPY --from=build /build/.env.example /opt/daybreak/.env

EXPOSE 8080
CMD ["./daybreak"]
