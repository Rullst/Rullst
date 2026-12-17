window.BENCHMARK_DATA = {
  "lastUpdate": 1797551082848,
  "repoUrl": "https://github.com/Rullst/Rullst",
  "entries": {
    "Rullst 13.1 Hot Paths Benchmark": [
      {
        "commit": {
          "author": {
            "email": "37526748+venelouis@users.noreply.github.com",
            "name": "@venelouis",
            "username": "venelouis"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "0950704f735658ae68cda7734cd5d20d2145f4fb",
          "message": "Merge pull request #1004 from Rullst/perf/v13-1-hot-path-benches\n\nperf(core): benchmark the 13.1 hot paths with a same-run ratio gate",
          "timestamp": "2026-12-17T20:30:46-03:00",
          "tree_id": "0d91134cbefa7347097a14b8ed2f3d5ececbb147",
          "url": "https://github.com/Rullst/Rullst/commit/0950704f735658ae68cda7734cd5d20d2145f4fb"
        },
        "date": 1797551077179,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145403,
            "range": "± 2441",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30329,
            "range": "± 100",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3090,
            "range": "± 52",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3810,
            "range": "± 135",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1331,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 898991,
            "range": "± 8433",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 919205,
            "range": "± 3070",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2186465,
            "range": "± 7558",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6364846,
            "range": "± 10802",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9391179,
            "range": "± 92937",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9781946,
            "range": "± 17251",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23161160,
            "range": "± 36621",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 66996683,
            "range": "± 731616",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25012294,
            "range": "± 79222",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 72500097,
            "range": "± 51663",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 90585629,
            "range": "± 567133",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 257652110,
            "range": "± 4189761",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 102,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 101,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 35,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 91,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 72,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1838,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1665,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2074,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 638,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3252,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2666,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 717,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3597,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3097,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 741,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3799,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3260,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 840,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3937,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3287,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1227,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6144,
            "range": "± 415",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5614,
            "range": "± 177",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1545,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8248,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8883,
            "range": "± 104",
            "unit": "ns/iter"
          }
        ]
      }
    ]
  }
}