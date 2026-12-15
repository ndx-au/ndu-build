#!/usr/bin/env bash
# Dedicated SSH identity on an ephemeral hosted CI runner.
set -euo pipefail
server_user=ndubuildfixture
work=$(mktemp -d)
port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
server_pid=
cleanup() {
    if [[ -n $server_pid ]]; then sudo kill "$server_pid" 2>/dev/null || true; fi
    sudo userdel "$server_user" 2>/dev/null || true
    sudo rm -rf -- "$work"
}
trap cleanup EXIT
chmod 755 "$work"
sudo useradd -M -d "$work/worker" -s /bin/bash "$server_user"
sudo passwd -d "$server_user" >/dev/null
sudo install -d -m 700 -o "$server_user" "$work/worker"
install -d -m 755 "$work/bin"
sudo install -d -m 755 /run/sshd
sudo install -m 755 target/debug/ndu-build scripts/ndu-build-ssh "$work/bin"
# Use the runner's installed toolchain without granting the worker access to runner files.
sudo cp -a --reflink=auto "$(rustc --print sysroot)" "$work/toolchain"
ssh-keygen -qt ed25519 -N '' -f "$work/client-key"
ssh-keygen -qt ed25519 -N '' -f "$work/server-key"
sudo install -o "$server_user" -m 600 "$work/client-key.pub" "$work/worker/authorized_keys"
cat >"$work/sshd_config" <<EOF
Port $port
ListenAddress 127.0.0.1
HostKey $work/server-key
PidFile $work/sshd.pid
AuthorizedKeysFile %h/authorized_keys
AllowUsers $server_user
UsePAM no
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitEmptyPasswords no
DisableForwarding yes
ForceCommand $work/bin/fixture-command
EOF
cat > "$work/bin/fixture-command" <<EOF
#!/bin/sh
export PATH="$work/bin:$work/toolchain/bin:/usr/bin:/bin"
export NDU_BUILD_TIMEOUT_SECS=5
exec "$work/bin/ndu-build-ssh" serve
EOF
# Exercise the installed invocation used by the client. Special test calls
# below transmit wire requests using the same account and SSH server.
chmod +x "$work/bin/fixture-command"
sudo /usr/sbin/sshd -f "$work/sshd_config" -E "$work/server.log"
server_pid=$(cat "$work/sshd.pid")
printf '[127.0.0.1]:%s %s\n' "$port" "$(cat "$work/server-key.pub")" > "$work/known_hosts"
cat > "$work/ssh_config" <<EOF
Host fixture
    HostName 127.0.0.1
    Port $port
    User $server_user
    IdentityFile $work/client-key
    IdentitiesOnly yes
    StrictHostKeyChecking yes
    UserKnownHostsFile $work/known_hosts
EOF
printf 'wrong-host %s\n' "$(cat "$work/client-key.pub")" >> "$work/known_hosts"
cat >> "$work/ssh_config" <<EOF
Host wrong-host
    HostName 127.0.0.1
    HostKeyAlias wrong-host
    Port $port
    User $server_user
    IdentityFile $work/client-key
    IdentitiesOnly yes
    StrictHostKeyChecking yes
    UserKnownHostsFile $work/known_hosts
EOF
mkdir "$work/client"
cat > "$work/client/ssh" <<EOF
#!/bin/sh
exec /usr/bin/ssh -F "$work/ssh_config" "\$@"
EOF
chmod +x "$work/client/ssh"
export PATH="$work/client:$PATH"
python3 tests/ssh_fixture.py "$work" "$PWD/scripts/ndu-build-ssh"
