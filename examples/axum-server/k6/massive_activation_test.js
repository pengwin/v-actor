// test activates a large number of actors

import http from 'k6/http';
import { check } from 'k6';

export let options = {
    vus: 2000, // Number of virtual users
    duration: '30s', // Duration of the test
};

export default function () {
    const url = 'http://localhost:5001/actor/TestVirtualActor/send/AddStateMessage';
    const payload = JSON.stringify({
        id: `${__VU}-${__ITER}`, // Unique ID for each test
        message: {
            value: 10,
        },
    });

    const params = {
        headers: {
            'Content-Type': 'application/json',
        },
    };

    const response = http.post(url, payload, params);

    check(response, {
        'is status 200': (r) => r.status === 200,
    });
}

