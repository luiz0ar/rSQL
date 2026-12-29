# Generates a CA and a CA-signed server certificate for the test MySQL.
# Uses openssl from a container, so no local openssl is required on Windows.
$ErrorActionPreference = 'Stop'
$dir = Join-Path $PSScriptRoot '..\docker\mysql\certs'
New-Item -ItemType Directory -Force $dir | Out-Null
$dir = (Resolve-Path $dir).Path

$script = @'
set -e
cd /certs
openssl req -x509 -newkey rsa:2048 -nodes -days 825 -keyout ca-key.pem -out ca.pem -subj "/CN=rsql-test-ca"
openssl req -newkey rsa:2048 -nodes -keyout server-key.pem -out server-req.pem -subj "/CN=localhost"
printf "subjectAltName=DNS:localhost,IP:127.0.0.1" > ext.cnf
openssl x509 -req -in server-req.pem -days 825 -CA ca.pem -CAkey ca-key.pem -CAcreateserial -out server-cert.pem -extfile ext.cnf
chmod 644 *.pem
rm -f server-req.pem ext.cnf ca.srl
'@

docker run --rm -v "${dir}:/certs" --entrypoint sh alpine/openssl -c $script
if ($LASTEXITCODE -ne 0) { throw 'Failed to generate certificates' }
Write-Host "Certificates written to $dir"
