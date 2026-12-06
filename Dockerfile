FROM rust:1.94.1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
ARG CARGO_BUILD_JOBS=2
RUN cargo build --locked --release --jobs "$CARGO_BUILD_JOBS"

FROM debian:bookworm-slim
LABEL org.opencontainers.image.source="https://github.com/skyrocketingHong/AppleWatchChallengeRadar"
COPY --from=build /src/target/release/challenge-radar /usr/local/bin/challenge-radar
USER 10001:10001
ENTRYPOINT ["/usr/local/bin/challenge-radar"]
CMD ["serve"]
