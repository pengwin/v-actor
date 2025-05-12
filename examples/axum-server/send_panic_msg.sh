#!/bin/bash

response=$(curl -s -w "%{http_code}" -X POST http://localhost:5001/actor/TestVirtualActor/send/PanicMessage \
-H "Content-Type: application/json" \
-d '{
    "id": "test-actor-1",
    "message": {
        "message": "Hello, world!"
    }
}' -o /dev/stdout)

status_code="${response: -3}"
response_body="${response::-3}"

echo "Status code: $status_code"
echo "Response from server: $response_body"
