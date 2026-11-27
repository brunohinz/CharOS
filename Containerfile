# CharOS: Bazzite (desktop) + uma interface inteiramente em caracteres.
#
# Etapa 1: compila o charsh. O Debian bookworm tem uma glibc mais antiga que a do
# Fedora do Bazzite, então o binário roda lá sem problema.
FROM docker.io/library/rust:1-bookworm AS build
RUN apt-get update \
 && apt-get install -y --no-install-recommends libudev-dev pkg-config \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY charsh/ .
RUN cargo build --release --locked

# Etapa 2: a imagem do sistema, em cima do Bazzite.
FROM ghcr.io/ublue-os/bazzite:stable

COPY --from=build /src/target/release/charsh /usr/bin/charsh
COPY image/ /

# cage: compositor que mostra uma janela por vez, em tela cheia
# foot: terminal leve, rápido e com cor de 24 bits
RUN dnf5 -y install cage foot jetbrains-mono-fonts-all \
 && dnf5 clean all \
 && chmod 0755 /usr/bin/charsh /usr/bin/charos-session

RUN bootc container lint
