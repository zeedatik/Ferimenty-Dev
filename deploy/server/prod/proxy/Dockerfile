FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends squid \
    && rm -rf /var/lib/apt/lists/*
COPY squid.conf /etc/squid/squid.conf
USER proxy
ENTRYPOINT ["/usr/sbin/squid", "-NYCd", "1", "-f", "/etc/squid/squid.conf"]
