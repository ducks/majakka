FROM rust:1.100-slim-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY examples examples
COPY fixtures/pointer.hex fixtures/
RUN --mount=type=tmpfs,target=/scratch CARGO_TARGET_DIR=/scratch/target CARGO_HOME=/scratch/cargo cargo build --release --locked --bin majakka --example pointer_control && cp /scratch/target/release/majakka /scratch/target/release/examples/pointer_control /app/
FROM python:3.13-slim-bookworm
WORKDIR /work
COPY --from=build /app/majakka /app/pointer_control /usr/local/bin/
COPY scripts/demo.py scripts/offline.py scripts/
COPY fixtures fixtures
COPY config/atlas.json config/
USER 65534:65534
CMD ["python3","scripts/demo.py","/usr/local/bin/majakka","/usr/local/bin/pointer_control"]
