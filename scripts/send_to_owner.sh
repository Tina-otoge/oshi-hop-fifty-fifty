#!/usr/bin/env bash
# Send a message to the project owner on Discord.
#
# Usage: scripts/send_to_owner.sh <message...>
# Credentials: scripts/discord.json  ->  {"token": "...", "channel_id": "..."}
# Long messages are split into Discord-sized chunks.

set -euo pipefail

readonly API_BASE="https://discord.com/api/v10"
readonly MAX_LEN=2000
readonly CHUNK_LEN=$((MAX_LEN - 50))

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
readonly creds="$script_dir/discord.json"

if (($# == 0)); then
    printf 'usage: %s <message>\n' "${0##*/}" >&2
    exit 2
fi

message=$*

if [[ ! -f $creds ]]; then
    printf 'send_to_owner: credentials not found: %s\n' "$creds" >&2
    exit 1
fi

token=$(jq -er '.token // empty' "$creds")
channel_id=$(jq -er '.channel_id // empty' "$creds")

if [[ -z $token || -z $channel_id ]]; then
    printf 'send_to_owner: %s must contain "token" and "channel_id"\n' "$creds" >&2
    exit 1
fi

send() {
    local text=$1 payload response status body

    payload=$(jq -n --arg content "$text" '{content: $content}')
    if ! response=$(curl -sS -w '\n%{http_code}' -X POST \
        -H "Authorization: Bot $token" \
        -H 'Content-Type: application/json' \
        -d "$payload" \
        "$API_BASE/channels/$channel_id/messages" 2>&1); then
        printf 'send_to_owner: request failed: %s\n' "$response" >&2
        return 1
    fi

    status=${response##*$'\n'}
    body=${response%$'\n'*}

    if [[ $status != 2* ]]; then
        printf 'send_to_owner: Discord returned HTTP %s: %s\n' "$status" "$body" >&2
        return 1
    fi
}

# Emits NUL-terminated chunks of at most CHUNK_LEN characters, preferring to
# break on a newline, then a space.
split_message() {
    local rest=$1 chunk head delim cut
    while ((${#rest} > CHUNK_LEN)); do
        chunk=${rest:0:CHUNK_LEN}
        cut=$CHUNK_LEN
        delim=''
        if [[ $chunk == *$'\n'* ]]; then
            delim=$'\n'
        elif [[ $chunk == *' '* ]]; then
            delim=' '
        fi
        if [[ -n $delim ]]; then
            head=${chunk%"$delim"*}
            ((${#head} > 0)) && cut=${#head}
        fi
        printf '%s\0' "${rest:0:cut}"
        rest=${rest:cut}
        [[ $rest == "$delim"* ]] && rest=${rest:1}
    done
    ((${#rest} == 0)) || printf '%s\0' "$rest"
}

while IFS= read -r -d '' chunk; do
    send "$chunk"
done < <(split_message "$message")
