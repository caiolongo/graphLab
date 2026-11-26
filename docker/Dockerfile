# syntax=docker/dockerfile:1.7
#
# Imagem de desenvolvimento, teste e empacotamento Linux do GraphLab.
#
#   dev        toolchain completo (Rust + Node + libs do Tauri). Usado pelo serviço `dev`.
#   test       código + dependências, roda `npm run build` e `cargo test`.
#   bundle     gera os pacotes Linux (.deb, .rpm) com `tauri build`.
#   artifacts  só os pacotes, para exportar com `--output`.
#
# Executáveis de Windows (.msi/.exe) e macOS não saem daqui: compile nativamente
# (`npm run tauri build`) nesses sistemas.

ARG RUST_VERSION=1
ARG NODE_MAJOR=24

FROM rust:${RUST_VERSION}-bookworm AS dev
ARG NODE_MAJOR
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      build-essential pkg-config curl wget file ca-certificates gnupg \
      libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev \
      librsvg2-dev libdbus-1-dev \
 && curl -fsSL https://deb.nodesource.com/setup_${NODE_MAJOR}.x | bash - \
 && apt-get install -y --no-install-recommends nodejs \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /app
# Sem keychain dentro do container: senhas só na memória do processo.
ENV GRAPHLAB_SECRET_BACKEND=memory \
    CARGO_TERM_COLOR=always
CMD ["bash"]

FROM dev AS test
COPY package.json package-lock.json ./
RUN --mount=type=cache,target=/root/.npm npm ci
COPY . .
# Dependências Rust ficam na imagem (e populam o volume cargo-registry do compose).
RUN cargo fetch --manifest-path src-tauri/Cargo.toml
CMD ["sh", "-c", "npm run build && cargo test --manifest-path src-tauri/Cargo.toml"]

FROM test AS bundle
ARG BUNDLES=deb,rpm
RUN --mount=type=cache,target=/app/src-tauri/target \
    npm run tauri build -- --bundles ${BUNDLES} \
 && mkdir -p /out \
 && find src-tauri/target/release/bundle -type f \( -name '*.deb' -o -name '*.rpm' -o -name '*.AppImage' \) \
      -exec cp {} /out/ \;

FROM scratch AS artifacts
COPY --from=bundle /out/ /
