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

# App files live outside the data directory
COPY --from=build /build/target/release/daybreak /usr/local/bin/daybreak
COPY --from=build /build/target/site /usr/local/share/daybreak/site

# Leptos reads this at runtime, so the site no longer has to sit in the working dir
ENV LEPTOS_SITE_ROOT=/usr/local/share/daybreak/site
ENV LEPTOS_SITE_ADDR="0.0.0.0:8080"

WORKDIR /data
VOLUME /data

EXPOSE 8080
CMD ["daybreak"]
