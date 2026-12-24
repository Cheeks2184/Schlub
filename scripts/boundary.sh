#!/usr/bin/env bash
# Host boundary for browsing beyond this machine (S5, decision D4).
# Design and limits: docs/s5.md#host-boundary. Schlub's checks: src/boundary.rs.
#
# A boundary is a named network namespace whose only way out is a firewall
# inside it that allows TCP to the exact addresses and ports of the allowed
# sites, and drops everything else for every process in it: DNS, UDP (QUIC),
# IPv6, other addresses and ports. Root records what it allows in
# /etc/schlub/boundaries/NAME; Schlub refuses sites beyond loopback unless it
# runs inside the namespace and that record covers them.
#
# Usage (as root, e.g. with sudo):
#   boundary.sh up NAME [--egress] [--allow-private] ORIGIN...
#       Create (or replace) boundary NAME allowing these origins. Names are
#       resolved now, on the host, to their IPv4 addresses; run `up` again when
#       a site's addresses change. Private and special addresses (10/8,
#       172.16/12, 192.168/16, 100.64/10, 169.254/16, ...) are refused unless
#       --allow-private. --egress lets traffic leave the host (forwarding and
#       NAT for the namespace's own subnet only); without it, the namespace
#       reaches only this host's side of its link (the gate's fixture).
#   boundary.sh run NAME -- COMMAND [ARGS...]
#       Run COMMAND inside the boundary as the user who invoked sudo.
#   boundary.sh status NAME      Show the record and the firewall's counters.
#   boundary.sh address NAME     Print this host's address on NAME's link (no root
#                                needed; the gate serves its sites there).
#   boundary.sh down NAME        Remove the namespace, its rules and record.
#
# Everything this script creates is named after NAME and removed by `down`:
# the namespace NAME, the link sbh-NAME/sbn-NAME, the host table ip
# schlub_NAME (only with --egress), /etc/schlub/boundaries/NAME and
# /run/schlub/NAME.state. With --egress it also turns on IPv4 forwarding and
# restores the previous setting on `down`.
set -euo pipefail

die() { echo "boundary.sh: $*" >&2; exit 2; }

records=/etc/schlub/boundaries
state_dir=/run/schlub

valid_name() { [[ $1 =~ ^[a-z0-9]{1,10}$ ]]; }

# The /30 for NAME: 10.231.X.Y, chosen from a hash of the name, so the same
# name gets the same addresses. Refuses if they are already in use elsewhere.
subnet_of() {
  local h
  h=$(printf '%s' "$1" | cksum | cut -d' ' -f1)
  local i=$(( h % 16384 ))
  local base=$(( i * 4 ))
  echo "10.231.$(( base / 256 )).$(( base % 256 ))"
}

addr_plus() { # a.b.c.d n -> a.b.c.(d+n)
  local IFS=.
  read -r a b c d <<<"$1"
  echo "$a.$b.$c.$(( d + $2 ))"
}

# Dotted-decimal IPv4 only: each part 0-255 with no leading zero, so that
# "010.0.0.1" (octal to some parsers) is not an address here at all.
octet='(25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])'
is_ipv4() { [[ $1 =~ ^$octet\.$octet\.$octet\.$octet$ ]]; }

# Private, loopback, link-local, carrier-grade NAT, documentation, benchmark,
# multicast and reserved. Parts are read as decimal (10#) whatever their form.
is_special() {
  local IFS=.
  read -r a b c _ <<<"$1"
  a=$((10#$a)); b=$((10#$b)); c=$((10#$c))
  (( a == 0 || a == 10 || a == 127 || a >= 224 )) && return 0
  (( a == 100 && b >= 64 && b <= 127 )) && return 0
  (( a == 169 && b == 254 )) && return 0
  (( a == 172 && b >= 16 && b <= 31 )) && return 0
  (( a == 192 && b == 168 )) && return 0
  (( a == 192 && b == 0 && (c == 0 || c == 2) )) && return 0
  (( a == 198 && (b == 18 || b == 19) )) && return 0
  (( a == 198 && b == 51 && c == 100 )) && return 0
  (( a == 203 && b == 0 && c == 113 )) && return 0
  return 1
}

cmd_down() {
  local name=$1
  local st=$state_dir/$name.state
  if [ -f "$st" ]; then
    # shellcheck disable=SC1090
    . "$st"
    if [ "${EGRESS:-0}" = 1 ]; then
      nft delete table ip "schlub_$name" 2>/dev/null || true
      if [ -n "${PREV_FORWARD:-}" ]; then sysctl -qw net.ipv4.ip_forward="$PREV_FORWARD" || true; fi
    fi
  fi
  ip netns del "$name" 2>/dev/null || true # also removes the link
  ip link del "sbh-$name" 2>/dev/null || true
  rm -f "$records/$name" "$st"
}

cmd_up() {
  local name=$1; shift
  local egress=0 private=0 origins=()
  for a in "$@"; do
    case $a in
      --egress) egress=1 ;;
      --allow-private) private=1 ;;
      -*) die "unknown option $a" ;;
      *) origins+=("$a") ;;
    esac
  done
  [ ${#origins[@]} -gt 0 ] || die "name at least one origin"

  # Resolve everything before changing anything.
  local lines=() elements=()
  for o in "${origins[@]}"; do
    [[ $o =~ ^(https?)://([A-Za-z0-9.-]+)(:([0-9]{1,5}))?/?$ ]] || die "$o: expected scheme://host[:port] (IPv4 or a name; no path)"
    local scheme=${BASH_REMATCH[1]} host=${BASH_REMATCH[2],,} port=${BASH_REMATCH[4]}
    [ -n "$port" ] || { [ "$scheme" = https ] && port=443 || port=80; }
    port=$((10#$port))
    (( port >= 1 && port <= 65535 )) || die "$o: the port must be 1-65535"
    local origin="$scheme://$host"
    if { [ "$scheme" = https ] && [ "$port" != 443 ]; } || { [ "$scheme" = http ] && [ "$port" != 80 ]; }; then origin="$origin:$port"; fi
    local addrs
    if is_ipv4 "$host"; then
      addrs=$host
    else
      [[ $host =~ ^[0-9.]+$ ]] && die "$host: not a dotted-decimal IPv4 address (0-255 per part, no leading zeros)"
      addrs=$(getent ahostsv4 "$host" | awk '{print $1}' | sort -u | tr '\n' ' ') || true
      [ -n "${addrs// }" ] || die "$host: no IPv4 address found"
    fi
    local list=()
    for ip in $addrs; do
      is_ipv4 "$ip" || die "$host resolved to $ip, which is not a plain IPv4 address"
      if is_special "$ip" && [ $private = 0 ]; then
        die "$origin resolves to $ip, a private or special address; pass --allow-private only if that is intended"
      fi
      list+=("$ip:$port")
      elements+=("$ip . $port")
    done
    lines+=("allow $origin $(IFS=,; echo "${list[*]}")")
  done

  local net host_ip ns_ip
  net=$(subnet_of "$name"); host_ip=$(addr_plus "$net" 1); ns_ip=$(addr_plus "$net" 2)

  # From here on a failure removes whatever was made, so no namespace is
  # ever left without its firewall (and no half-made boundary has a record).
  UP_NAME=$name UP_DONE=0
  trap 'if [ "$UP_DONE" != 1 ]; then cmd_down "$UP_NAME" >/dev/null 2>&1; fi' EXIT
  cmd_down "$name"
  # Read whole before matching: `grep -q` closing the pipe early would fail
  # the pipeline under pipefail and hide a match.
  local in_use
  in_use=$(ip -4 -o addr show)
  if [[ $in_use == *" $host_ip/"* ]]; then die "address $host_ip is already in use on this host"; fi

  ip netns add "$name"

  # The boundary itself: in the namespace, for every process, in place
  # before the namespace has any link out. New TCP connections only to the
  # allowed address-port pairs. Everything else is
  # counted and refused at once: TCP with a reset (connection refused rather
  # than a long timeout), anything else dropped (the sender sees EPERM).
  local set_elems
  set_elems=$(IFS=,; echo "${elements[*]}")
  ip netns exec "$name" nft -f - <<EOF
table inet schlub {
  counter allowed {}
  counter denied {}
  set sites { type ipv4_addr . inet_service; elements = { $set_elems } }
  chain output {
    type filter hook output priority 0; policy drop;
    oif "lo" accept
    ct state established,related accept
    meta nfproto ipv4 meta l4proto tcp ct state new ip daddr . tcp dport @sites counter name allowed accept
    meta l4proto tcp counter name denied reject with tcp reset
    counter name denied drop
  }
  chain input {
    type filter hook input priority 0; policy drop;
    iif "lo" accept
    ct state established,related accept
    drop
  }
}
EOF

  # Only now a link out, and the namespace's own addresses.
  ip link add "sbh-$name" type veth peer name "sbn-$name"
  ip link set "sbn-$name" netns "$name"
  ip addr add "$host_ip/30" dev "sbh-$name"
  ip link set "sbh-$name" up
  ip -n "$name" link set lo up
  ip -n "$name" addr add "$ns_ip/30" dev "sbn-$name"
  ip -n "$name" link set "sbn-$name" up
  ip -n "$name" route add default via "$host_ip"
  ip netns exec "$name" sysctl -qw net.ipv6.conf.all.disable_ipv6=1 net.ipv6.conf.default.disable_ipv6=1

  local prev_forward=""
  [ $egress = 1 ] && prev_forward=$(sysctl -n net.ipv4.ip_forward)
  # The state `down` undoes, written before the host is changed.
  mkdir -p "$state_dir"
  printf 'EGRESS=%s\nPREV_FORWARD=%s\nHOST_IP=%s\nNS_IP=%s\n' "$egress" "$prev_forward" "$host_ip" "$ns_ip" >"$state_dir/$name.state"
  if [ $egress = 1 ]; then
    # The host repeats the namespace's rule for traffic it forwards, and NATs
    # only the namespace's own subnet. Other forwarding on the host is untouched.
    nft -f - <<EOF
table ip schlub_$name {
  set sites { type ipv4_addr . inet_service; elements = { $set_elems } }
  chain forward {
    type filter hook forward priority -10; policy accept;
    iifname "sbh-$name" ct state established,related accept
    iifname "sbh-$name" meta l4proto tcp ip daddr . tcp dport @sites accept
    iifname "sbh-$name" drop
    oifname "sbh-$name" ct state established,related accept
    oifname "sbh-$name" drop
  }
  chain postrouting {
    type nat hook postrouting priority 100;
    ip saddr $ns_ip oifname != "sbh-$name" masquerade
  }
}
EOF
    sysctl -qw net.ipv4.ip_forward=1
  fi

  # The record Schlub checks: root's, in root's folders, written atomically.
  install -d -m 0755 -o root -g root /etc/schlub "$records"
  local tmp
  tmp=$(mktemp "$records/.$name.XXXXXX")
  { echo "schlub-boundary 1"; printf '%s\n' "${lines[@]}"; } >"$tmp"
  chmod 0644 "$tmp"; chown root:root "$tmp"
  mv -f "$tmp" "$records/$name"
  UP_DONE=1
  echo "boundary $name is up: namespace $name, this host is $host_ip from inside, egress=$egress"
  cat "$records/$name"
}

cmd_run() {
  local name=$1; shift
  [ "${1:-}" = "--" ] && shift
  [ $# -gt 0 ] || die "name a command to run"
  [ -e "/run/netns/$name" ] || die "boundary $name is not up"
  # Only a finished boundary: its record written and its firewall in place.
  [ -f "$records/$name" ] || die "boundary $name has no record; run \`up\` again"
  ip netns exec "$name" nft list table inet schlub >/dev/null 2>&1 || die "boundary $name has no firewall; run \`up\` again"
  local uid=${SUDO_UID:-} gid=${SUDO_GID:-}
  [ -n "$uid" ] && [ "$uid" != 0 ] || die "run this through sudo as an ordinary user; the command runs as that user"
  local user home
  user=$(getent passwd "$uid" | cut -d: -f1); home=$(getent passwd "$uid" | cut -d: -f6)
  exec ip netns exec "$name" setpriv --reuid="$uid" --regid="$gid" --init-groups \
    env -i HOME="$home" USER="$user" LOGNAME="$user" PATH="$home/.cargo/bin:/usr/local/bin:/usr/bin:/bin" \
    LANG="${LANG:-C.UTF-8}" TMPDIR="${TMPDIR_INSIDE:-/tmp}" ${SCHLUB_ENGINE:+SCHLUB_ENGINE="$SCHLUB_ENGINE"} "$@"
}

cmd_status() {
  local name=$1
  [ -e "/run/netns/$name" ] || die "boundary $name is not up"
  cat "$records/$name"
  ip netns exec "$name" nft list counters table inet schlub
}

[ $# -ge 2 ] || die "usage: boundary.sh up|run|status|down|address NAME ..."
verb=$1; name=$2; shift 2
valid_name "$name" || die "$name: a boundary name is 1-10 lowercase letters and digits"
if [ "$verb" = address ]; then addr_plus "$(subnet_of "$name")" 1; exit 0; fi
[ "$(id -u)" = 0 ] || die "run as root (sudo $0 $verb $name ...)"
case $verb in
  up) cmd_up "$name" "$@" ;;
  run) cmd_run "$name" "$@" ;;
  status) cmd_status "$name" ;;
  down) cmd_down "$name"; echo "boundary $name is down" ;;
  *) die "unknown command $verb" ;;
esac
