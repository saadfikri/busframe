#!/bin/bash
# hour.sh CLIENT LM FOLDER SECONDS: the client against the device of libmodbus for that long, and its memory each minute (KB).
# The exit status is that of the client.
"$2" server 15040 > /dev/null & device=$!; sleep 1
"$1" 127.0.0.1:15040 "$3/requests.txt" "$4" > /dev/null 2> "$3/hour.err" & client=$!
while kill -0 $client 2> /dev/null; do echo "$SECONDS s: client $(ps -o rss= -p $client) KB, device $(ps -o rss= -p $device) KB"; sleep 60; done
wait $client; status=$?; echo "exit status $status"; cat "$3/hour.err"; kill $device; exit $status
