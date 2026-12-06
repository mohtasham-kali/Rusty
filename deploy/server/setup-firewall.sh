#!/usr/bin/env bash
set -euo pipefail

# Hardened Server-Level Network Firewall: UFW + CrowdSec (100% Free & Open Source)
# Run as root on Ubuntu/Debian production servers: sudo bash deploy/server/setup-firewall.sh

if [ "$(id -u)" -ne 0 ]; then
  echo "Please run as root: sudo bash $0" >&2
  exit 1
fi

echo "[1/4] Configuring UFW default-deny network firewall..."
apt-get update -y
apt-get install -y ufw curl gnupg apt-transport-https

ufw default deny incoming
ufw default allow outgoing
ufw limit 22/tcp comment "Rate-limited SSH"
ufw allow 80/tcp comment "HTTP (redirected to HTTPS / WAF)"
ufw allow 443/tcp comment "HTTPS"
ufw --force enable

echo "[2/4] Installing CrowdSec intrusion prevention engine..."
curl -s https://install.crowdsec.net | sh
apt-get install -y crowdsec crowdsec-firewall-bouncer-iptables

echo "[3/4] Installing recommended CrowdSec HTTP/SSH collections..."
cscli collections install crowdsecurity/linux
cscli collections install crowdsecurity/sshd
cscli collections install crowdsecurity/nginx
cscli collections install crowdsecurity/base-http-scenarios

echo "[4/4] Reloading services..."
systemctl enable --now crowdsec
systemctl enable --now crowdsec-firewall-bouncer
systemctl reload crowdsec

ufw status verbose
cscli metrics
echo "Server-level UFW + CrowdSec firewall configured successfully."

