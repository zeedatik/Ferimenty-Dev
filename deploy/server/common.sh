# Configuración común de los scripts que corren en TU Mac. No hay IP, usuario ni llave en el repositorio: se pasan
# por variables de entorno (ver README.md).
set -euo pipefail
: "${FERIMENTY_SERVER:?define FERIMENTY_SERVER=usuario@host}"
: "${FERIMENTY_SSH_KEY:?define FERIMENTY_SSH_KEY=/ruta/a/tu/llave}"
FERIMENTY_DOMAIN="${FERIMENTY_DOMAIN:-ferimenty.com}"
REMOTE_DIR="${FERIMENTY_REMOTE_DIR:-ferimenty}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SSH_OPTS=(-o BatchMode=yes -o ConnectTimeout=10 -i "$FERIMENTY_SSH_KEY")
rsh() { ssh "${SSH_OPTS[@]}" "$FERIMENTY_SERVER" "$@"; }
# La llave lleva frase de paso: la carga la persona, no un script.
if ! ssh-add -l >/dev/null 2>&1; then
  echo "La llave SSH no está cargada. Ejecuta en tu terminal:  ssh-add --apple-use-keychain $FERIMENTY_SSH_KEY" >&2
  exit 1
fi
