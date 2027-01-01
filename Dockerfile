# syntax=docker/dockerfile:1

# 1) Build the web interface (platform independent, hence on the build platform)
FROM --platform=$BUILDPLATFORM node:24-bookworm-slim AS frontend
WORKDIR /src/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY frontend/ ./
RUN npm run build

# 2) Build the program: always on the build platform, as a cross build for a foreign target platform.
#    This avoids emulation (QEMU), under which compiler and linker can crash. In CI the builds run on
#    matching runners; there the build platform equals the target platform.
FROM --platform=$BUILDPLATFORM rust:1-bookworm AS build
ARG TARGETPLATFORM
ARG BUILDPLATFORM
# Commit of the build (CI: github.sha); `newsletter --version` names it.
ARG REVISION=lokal
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc \
    CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
RUN set -eu; \
    case "$TARGETPLATFORM" in \
      linux/amd64) t=x86_64-unknown-linux-gnu; pak="gcc-x86-64-linux-gnu libc6-dev-amd64-cross" ;; \
      linux/arm64) t=aarch64-unknown-linux-gnu; pak="gcc-aarch64-linux-gnu libc6-dev-arm64-cross" ;; \
      *) echo "Zielplattform $TARGETPLATFORM nicht unterstützt" >&2; exit 1 ;; \
    esac; \
    if [ "$TARGETPLATFORM" != "$BUILDPLATFORM" ]; then \
      apt-get update && apt-get install -y --no-install-recommends $pak && rm -rf /var/lib/apt/lists/*; \
    fi; \
    rustup target add "$t"; \
    echo "$t" > /rust-target
WORKDIR /src
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY migrations ./migrations
# Heading font of the assistant sign-in page, compiled into the program.
COPY frontend/src/verwaltung/fonts ./frontend/src/verwaltung/fonts
# Words for the states of a person, shared with the web interface.
COPY frontend/src/verwaltung/status-words.json ./frontend/src/verwaltung/
# Offered for download in the administration (website files for way A).
COPY sdk/php ./sdk/php
COPY --from=frontend /src/frontend/dist ./frontend/dist
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    t=$(cat /rust-target) && NEWSLETTER_REVISION="$REVISION" cargo build --release --locked --target "$t" && \
    cp "target/$t/release/newsletter" /newsletter

# 3) Slim runtime image without root
FROM gcr.io/distroless/cc-debian12:nonroot
ARG REVISION=lokal
LABEL org.opencontainers.image.source="https://github.com/MagicalWig34653/newsletter-rs" \
      org.opencontainers.image.licenses="AGPL-3.0-or-later" \
      org.opencontainers.image.revision="$REVISION"
COPY --from=build /newsletter /usr/local/bin/newsletter
# Change list: deploy/swarm/update.sh shows it before every update.
COPY CHANGELOG.md /usr/share/newsletter/CHANGELOG.md
COPY LICENSE /usr/share/newsletter/LICENSE
ENV NEWSLETTER_LISTEN=0.0.0.0:8080
EXPOSE 8080
# The image has neither a shell nor curl; the program checks /ready itself.
HEALTHCHECK --interval=30s --timeout=10s --start-period=20s --retries=3 \
  CMD ["/usr/local/bin/newsletter", "healthcheck"]
USER nonroot:nonroot
ENTRYPOINT ["/usr/local/bin/newsletter"]
