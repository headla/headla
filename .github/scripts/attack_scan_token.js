// Signs the requests of ZAP in as the person of the attack scan (issue #501). An access token lives 15 minutes and a scan runs longer,
// so attack_scan_server.py renews it and keeps the current one in a file; this script reads that file for every request.
// Each request also comes from another address (the block for benchmarks, RFC 2544): the server counts failed sign-ins for the address, and
// a scan from one address would meet 429 on those routes after 20 attempts, which also looks like an injection that worked.
// attack_scan_plan.py puts the path of the file in the place of TOKEN_FILE.
var Files = Java.type("java.nio.file.Files");
var Paths = Java.type("java.nio.file.Paths");

function sendingRequest(msg, initiator, helper) {
  var token = new java.lang.String(Files.readAllBytes(Paths.get("TOKEN_FILE")), "UTF-8").trim();
  msg.getRequestHeader().setHeader("Authorization", "Bearer " + token);
  var part = function () { return Math.floor(Math.random() * 254) + 1; };
  msg.getRequestHeader().setHeader("X-Forwarded-For", "198.18." + part() + "." + part());
}

function responseReceived(msg, initiator, helper) {}
