#!/bin/sh
set -eu

# Allow callers to invoke either `queue:work` or `./ticketrs queue:work`.
if [ "${1:-}" = "./ticketrs" ] || [ "${1:-}" = "ticketrs" ]; then
    shift
fi

mkdir -p storage/app storage/logs

should_migrate=false
if [ "${TICKET_AUTO_MIGRATE:-true}" = "true" ]; then
    case "${1:-}" in
        ""|serve)
            should_migrate=true
            ;;
        -h|--help|-V|--version)
            ;;
        -*)
            should_migrate=true
            ;;
    esac
fi

if [ "$should_migrate" = "true" ]; then
    ./ticketrs migrate --force
fi

exec ./ticketrs "$@"
