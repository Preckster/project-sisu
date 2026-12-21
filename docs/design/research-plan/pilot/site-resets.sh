#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Does a site reset the connection while the secure connection is being set up? (Issue #472, W4.)
#
# Usage: bash site-resets.sh [HOST [TRIES]]      (defaults: expired.badssl.com, 30)
#
# Opens TRIES secure connections to https://HOST/ with `curl`, which has nothing to do with the
# browser, and counts how each one ended. For a site whose certificate has run out, a good
# connection ends with "the certificate has run out" (curl's exit code 60). A connection that the
# site's side cut off while the two were still agreeing on the encryption ends with "connection
# reset" (curl's exit code 35 or 56), and in the browser such a connection never gets as far as
# the certificate, so the page that the person gets is not the warning about the certificate.
# Needs `curl` only.

set -o errexit
set -o nounset
set -o pipefail

host=${1:-expired.badssl.com}
tries=${2:-30}
results=$(mktemp)
trap 'rm -f "${results}"' EXIT
i=0
while [[ "${i}" -lt "${tries}" ]]; do
    if curl --silent --output /dev/null --max-time 15 "https://${host}/" 2>/dev/null; then
        echo 0 >> "${results}"
    else
        echo "$?" >> "${results}"
    fi
    i=$((i + 1))
done
echo "${tries} secure connections to ${host}, ended by:"
for code in 0 60 35 56 28 6 7; do
    n=$(grep -cx "${code}" "${results}" || true)
    [[ "${n}" -gt 0 ]] || continue
    case ${code} in
        0) what="the page arrived (the certificate was good)" ;;
        60) what="the certificate could not be trusted (it has run out, or is not known)" ;;
        35|56) what="the connection was reset while the encryption was set up" ;;
        28) what="no answer in 15 seconds" ;;
        6) what="the name could not be looked up" ;;
        7) what="no connection could be made" ;;
    esac
    echo "  ${n}  curl exit ${code}: ${what}"
done
