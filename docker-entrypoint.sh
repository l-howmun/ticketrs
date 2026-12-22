#!/bin/sh
set -eu

# Allow callers to invoke either `queue:work` or `./ticketrs queue:work`.
if [ "${1:-}" = "./ticketrs" ] || [ "${1:-}" = "ticketrs" ]; then
    shift
fi

mkdir -p storage/app storage/logs

if [ -z "${SERVER_PORT:-}" ] && [ -n "${PORT:-}" ]; then
    export SERVER_PORT="$PORT"
fi

if [ -z "${APP_URL:-}" ] && [ -n "${RENDER_EXTERNAL_URL:-}" ]; then
    export APP_URL="$RENDER_EXTERNAL_URL"
fi

# Normalize Render-generated 256-bit base64 APP_KEY values to Laravel's `base64:` prefix...
if [ -n "${APP_KEY:-}" ]; then
    case "$APP_KEY" in
        base64:*)
            ;;
        *)
            if [ "${#APP_KEY}" -ne 32 ]; then
                normalized_key="$(printf '%s' "$APP_KEY" | tr '_-' '/+')"
                case "$(( ${#normalized_key} % 4 ))" in
                    2) normalized_key="${normalized_key}==" ;;
                    3) normalized_key="${normalized_key}=" ;;
                esac
                if printf '%s' "$normalized_key" | base64 -d >/dev/null 2>&1; then
                    decoded_len="$(printf '%s' "$normalized_key" | base64 -d 2>/dev/null | wc -c | tr -d ' ')"
                    if [ "$decoded_len" = "32" ]; then
                        export APP_KEY="base64:${normalized_key}"
                    fi
                fi
            fi
            ;;
    esac
fi

is_serve_cmd=false
case "${1:-}" in
    ""|serve)
        is_serve_cmd=true
        ;;
    -h|--help|-V|--version)
        ;;
    -*)
        is_serve_cmd=true
        ;;
esac

if [ "$is_serve_cmd" = "true" ]; then
    if [ "${TICKET_AUTO_MIGRATE:-true}" = "true" ]; then
        ./ticketrs migrate --force
    fi
    if [ "${TICKET_AUTO_SEED:-false}" = "true" ] && [ "${APP_ENV:-production}" != "production" ]; then
        ./ticketrs db:seed
    fi
fi

exec ./ticketrs "$@"
