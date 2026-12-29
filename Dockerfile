# The official Rust build image includes the C toolchain for bundled SQLite.
FROM rust:1.98.0-bookworm AS build-inputs
WORKDIR /build
# .dockerignore allowlists only the manifest, lockfile and declared target sources.
COPY . ./
# Inspect the isolated manifest. Only a full build validates implicit target paths.
RUN cargo metadata --no-deps --format-version 1 > /tmp/cargo-metadata.json

FROM build-inputs AS build
# Bound Cargo compilation to control memory use.
ARG BUILD_JOBS=1
# The cloud host connects to an independently deployed AnySeek service.
RUN cargo build --release --locked --no-default-features --features host --bin origence -j ${BUILD_JOBS}

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --create-home context \
    && mkdir -p /data && chown context:context /data
COPY --from=build /build/target/release/origence /usr/local/bin/origence
USER context
ENV OC_DATA_DIR=/data
EXPOSE 8080
ENTRYPOINT ["origence"]
CMD ["serve", "--bind", "0.0.0.0:8080"]
