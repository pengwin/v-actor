#!/bin/bash

id=${1:-test-actor-1}

response=$(curl -s -w "%{http_code}" -X POST http://localhost:5001/actor/TestVirtualActor/send/AddStateMessage \
-H "Content-Type: application/json" \
-d "{
    \"id\": \"$id\",
    \"message\": {
        \"value\": 10
    }
}" -o /dev/stdout)

status_code="${response: -3}"
response_body="${response::-3}"

echo "Status code: $status_code"
echo "Response from server: $response_body"
