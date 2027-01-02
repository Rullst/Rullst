window.BENCHMARK_DATA = {
  "lastUpdate": 1798894567096,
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
      },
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
          "id": "1c14698cc6a3e5f04f72fd90b403d1c230361b85",
          "message": "Merge pull request #1009 from Rullst/docs/site-upgrade-steps-hot-paths\n\ndocs(site): add the 13.0 to 13.1 upgrade steps and the hot-path benchmark link",
          "timestamp": "2026-12-17T21:04:16-03:00",
          "tree_id": "d6db18f08e91b9df4207dc768b3223d9edfe7d55",
          "url": "https://github.com/Rullst/Rullst/commit/1c14698cc6a3e5f04f72fd90b403d1c230361b85"
        },
        "date": 1797553129061,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145791,
            "range": "± 14841",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30252,
            "range": "± 1062",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3084,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3784,
            "range": "± 123",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1340,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 889247,
            "range": "± 5672",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 920851,
            "range": "± 6994",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2197337,
            "range": "± 10829",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6392686,
            "range": "± 61839",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9445144,
            "range": "± 57859",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9851067,
            "range": "± 169337",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23305924,
            "range": "± 52852",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 67426922,
            "range": "± 772446",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25094274,
            "range": "± 111630",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 72843309,
            "range": "± 102317",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 90697517,
            "range": "± 609360",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 258838104,
            "range": "± 645257",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 102,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 101,
            "range": "± 3",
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
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1786,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1688,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2087,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 620,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3314,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2648,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 706,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3549,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3087,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 720,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3737,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3172,
            "range": "± 176",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 825,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3872,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3272,
            "range": "± 69",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1225,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6092,
            "range": "± 95",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5575,
            "range": "± 100",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1510,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8360,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8946,
            "range": "± 138",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "527e2e054925d4b739c674ee59bde7459baa29d8",
          "message": "chore(github): list the Rullst organization in GitHub Sponsors funding (#1024)\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-18T15:27:05-03:00",
          "tree_id": "63cf742393bd2ce95a2bcbf458ec4f731b0bf64e",
          "url": "https://github.com/Rullst/Rullst/commit/527e2e054925d4b739c674ee59bde7459baa29d8"
        },
        "date": 1797619315555,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1008107,
            "range": "± 1869",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 38436,
            "range": "± 1774",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2464,
            "range": "± 154",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3081,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1002,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 777342,
            "range": "± 4102",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 867179,
            "range": "± 55263",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1810374,
            "range": "± 100671",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5042770,
            "range": "± 225940",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8190140,
            "range": "± 428355",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 8545743,
            "range": "± 22370",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 18455220,
            "range": "± 89057",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 52653101,
            "range": "± 225284",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 19417478,
            "range": "± 66244",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 55496749,
            "range": "± 2646712",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 73275492,
            "range": "± 951610",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 208387680,
            "range": "± 16064369",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 94,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 88,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 36,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 99,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 59,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1313,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1221,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1481,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 469,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2502,
            "range": "± 144",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2000,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 523,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3217,
            "range": "± 298",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2355,
            "range": "± 108",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 538,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2931,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2441,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 614,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3059,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2553,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 889,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4990,
            "range": "± 148",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4584,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1116,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6953,
            "range": "± 458",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 7396,
            "range": "± 58",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "3b8c8848e2258ef0dc20831a9b7de2b8d317ff74",
          "message": "docs: explain in plain words what html! gives an application (#1029)\n\n* docs(readme): explain in plain words what html! gives an application\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs(site): explain html! on the landing and in the comparison's rendering topic and glossary\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs: present escaping as common, the build-time check as the difference, and html! as the default\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs: lead with the build-time check and give not-locked-in its own line\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-18T21:41:47-03:00",
          "tree_id": "614a85c48564ae9fba1482d19cc85ecc3a801354",
          "url": "https://github.com/Rullst/Rullst/commit/3b8c8848e2258ef0dc20831a9b7de2b8d317ff74"
        },
        "date": 1797642989852,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1305520,
            "range": "± 1495",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35130,
            "range": "± 1067",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3852,
            "range": "± 209",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4738,
            "range": "± 58",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1621,
            "range": "± 40",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1207270,
            "range": "± 8395",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1237749,
            "range": "± 5022",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2865839,
            "range": "± 13071",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 8338680,
            "range": "± 63849",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12947049,
            "range": "± 174094",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 13670135,
            "range": "± 197406",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 30375687,
            "range": "± 233276",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 88425524,
            "range": "± 570065",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 35879492,
            "range": "± 278638",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 106158951,
            "range": "± 1141308",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 120759214,
            "range": "± 990860",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 346612349,
            "range": "± 2193164",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 121,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 127,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 44,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 109,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 94,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2233,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2038,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2453,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 789,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4049,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3200,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 865,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4520,
            "range": "± 63",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3768,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 886,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4729,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3964,
            "range": "± 80",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1015,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4918,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4060,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1517,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7772,
            "range": "± 46",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7099,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1897,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 11107,
            "range": "± 63",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 12013,
            "range": "± 120",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "eeb30dfb04d4e22003613be7a8411d181532a189",
          "message": "fix(cli): link the right upgrade checklists and name hidden rules (#1027)\n\n* fix(cli): link the right upgrade checklists and name hidden rules\n\n- Map 13.0.0-rc.2 and later to the rc.2 to 13.0.0 checklist and add the\n  13.0 to 13.1 section for 13.1+ targets (#1006, #1010).\n- Name each hidden rule with its count in the plan and JSON (#1011).\n- Give the [app] behavior advice without Rullst.toml only to packages\n  that build an executable (#1011).\n- Add V13-STUDIO-LAYOUT-STRING for Studio's String layout helper (#1011).\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(cli): cover parenthesized and borrowed studio_layout interpolations\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-18T23:09:25-03:00",
          "tree_id": "04de364fb453da3653800a39f9ae748b8cc76db6",
          "url": "https://github.com/Rullst/Rullst/commit/eeb30dfb04d4e22003613be7a8411d181532a189"
        },
        "date": 1797647776905,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306044,
            "range": "± 6303",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35370,
            "range": "± 588",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3935,
            "range": "± 191",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4822,
            "range": "± 69",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1590,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1227316,
            "range": "± 16366",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1271498,
            "range": "± 15629",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2872255,
            "range": "± 62713",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 8298633,
            "range": "± 68524",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12631277,
            "range": "± 138713",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 13287412,
            "range": "± 130920",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 30395300,
            "range": "± 263767",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 88405797,
            "range": "± 893194",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 35913789,
            "range": "± 290755",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 105662787,
            "range": "± 1250565",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 120871512,
            "range": "± 8133982",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 347826335,
            "range": "± 2246848",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 121,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 128,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 109,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 96,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2157,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1959,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2476,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 801,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3987,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3209,
            "range": "± 53",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 889,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4456,
            "range": "± 91",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3682,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 933,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4639,
            "range": "± 70",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3875,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1044,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4865,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3943,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1589,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7851,
            "range": "± 227",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7119,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1939,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 11164,
            "range": "± 168",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 11810,
            "range": "± 283",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "0db5d768ba1b058811cd202f718069689f2ab9ba",
          "message": "fix(cli): run the declared behavior's WAF rules in generated security tests (#1031)\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-19T03:32:26Z",
          "tree_id": "c67e981ac7645ce2d16cba034d3ffa920cf1ba5b",
          "url": "https://github.com/Rullst/Rullst/commit/0db5d768ba1b058811cd202f718069689f2ab9ba"
        },
        "date": 1797652018241,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1146286,
            "range": "± 5172",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30444,
            "range": "± 1139",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3079,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3770,
            "range": "± 95",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1359,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 886925,
            "range": "± 9851",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 935275,
            "range": "± 9740",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2209604,
            "range": "± 5304",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6343659,
            "range": "± 55257",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9549385,
            "range": "± 90721",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9933744,
            "range": "± 147375",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23315929,
            "range": "± 116633",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 67133136,
            "range": "± 451494",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25164917,
            "range": "± 70592",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 72991443,
            "range": "± 533118",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 91191914,
            "range": "± 739405",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 259636517,
            "range": "± 1140859",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 103,
            "range": "± 2",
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
            "value": 36,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 91,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 73,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1788,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1663,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2081,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 633,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3268,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2673,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 701,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3558,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3034,
            "range": "± 61",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 722,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3709,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3221,
            "range": "± 65",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 835,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3836,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3293,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1243,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6078,
            "range": "± 81",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5543,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1522,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8320,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8903,
            "range": "± 37",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "c1561caf801acd82c45f9e0b6bb9625d6b9c46ae",
          "message": "feat(ai): opt-in truncated replies for Anthropic and OpenAI-compatible providers (#1035)\n\n* feat(ai): opt-in truncated replies for Anthropic and OpenAI-compatible providers\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(ai): assert the text of each incomplete Anthropic reply error\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-19T03:47:42-03:00",
          "tree_id": "5acdce0bae05435602de54179c0e4d3ea8319640",
          "url": "https://github.com/Rullst/Rullst/commit/c1561caf801acd82c45f9e0b6bb9625d6b9c46ae"
        },
        "date": 1797666016328,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1297727,
            "range": "± 27527",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 44320,
            "range": "± 1257",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3201,
            "range": "± 159",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3920,
            "range": "± 141",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1321,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1017308,
            "range": "± 16260",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1075381,
            "range": "± 15294",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2296522,
            "range": "± 27664",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6601643,
            "range": "± 121079",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 10823850,
            "range": "± 162574",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 11151639,
            "range": "± 180768",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23399772,
            "range": "± 222394",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 67730820,
            "range": "± 1735052",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25807794,
            "range": "± 412794",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 76442542,
            "range": "± 1152744",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 97241406,
            "range": "± 2072601",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 271078398,
            "range": "± 3827361",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 122,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 111,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 45,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 112,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 80,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1787,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1630,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1962,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 598,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3249,
            "range": "± 93",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2602,
            "range": "± 69",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 676,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3676,
            "range": "± 106",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3088,
            "range": "± 72",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 693,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3815,
            "range": "± 72",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3257,
            "range": "± 73",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 809,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4021,
            "range": "± 102",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3311,
            "range": "± 94",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1156,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6301,
            "range": "± 283",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5660,
            "range": "± 175",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1408,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8696,
            "range": "± 224",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9337,
            "range": "± 272",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "2027cab011ca4f4629876fc25fc04924ca499f08",
          "message": "fix(nexus): scope the webhooks panel to the request tenant and hide expired retries (#1036)\n\n* fix(nexus): scope the webhooks panel to the request tenant and hide expired retries\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(nexus): hide every webhook outbox from a tenant member without a selected tenant\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-19T09:16:28Z",
          "tree_id": "201a06292642f1d333b44bcc7e7b6c5c25bf3c72",
          "url": "https://github.com/Rullst/Rullst/commit/2027cab011ca4f4629876fc25fc04924ca499f08"
        },
        "date": 1797672577180,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306175,
            "range": "± 2259",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35877,
            "range": "± 620",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3875,
            "range": "± 131",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4757,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1621,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1207648,
            "range": "± 8995",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1243860,
            "range": "± 5309",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2868329,
            "range": "± 8507",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 8305895,
            "range": "± 7419",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12496029,
            "range": "± 50409",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 12970041,
            "range": "± 33718",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 30173139,
            "range": "± 77918",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 87978132,
            "range": "± 726323",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 35613341,
            "range": "± 122727",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 106438581,
            "range": "± 1120043",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 119731647,
            "range": "± 809019",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 345202847,
            "range": "± 1883255",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 121,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 127,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 108,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 96,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2245,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2055,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2465,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 786,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4021,
            "range": "± 73",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3180,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 864,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4550,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3738,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 911,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4734,
            "range": "± 68",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3891,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1025,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4979,
            "range": "± 71",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4057,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1518,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7968,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7143,
            "range": "± 65",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1919,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 11520,
            "range": "± 168",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 12282,
            "range": "± 105",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "cc831aaee2aae322767e70584b42841a5d3062f9",
          "message": "fix(core): keep WAL mode and sidecars safe across SQLite restores (#1034)\n\n* fix(core): keep WAL mode and sidecars safe across SQLite restores\n\nRecord the source journal mode in backup metadata and put a WAL database\nback in WAL mode before installing it (#1016). Set the replaced\ndatabase's -wal/-shm/-journal aside and put them back if the final rename\nfails. Refuse a restore over a rollback-journal database unless the\ncaller confirms the application is stopped (--app-stopped). Checksum and\nwrite snapshots off the async runtime threads (#995).\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* chore(core): record the new SQLite backup API in the public API listing\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(core): drop the untestable error path of the staged WAL cleanup\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(core): never replace a database created during a restore\n\nA restore to a missing target now links the staged file into place and\nfails with TargetExists if a database appeared during the download. Sync\nthe directory after setting the sidecars aside and again after the\nrename, before deleting them. Document leftover .rullst-restore files and\ntest that an rc.1 record without journal_mode parses.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* refactor(core): drop the equivalent AlreadyExists arm of the restore link\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(core): accept a directory sidecar being set aside on Windows\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-19T09:32:47Z",
          "tree_id": "0419a3bdc2d1188b9893378ef22a0517528a6064",
          "url": "https://github.com/Rullst/Rullst/commit/cc831aaee2aae322767e70584b42841a5d3062f9"
        },
        "date": 1797673491541,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1093706,
            "range": "± 3073",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 38606,
            "range": "± 1040",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2639,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3295,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1090,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 841435,
            "range": "± 28730",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 889452,
            "range": "± 26444",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1945026,
            "range": "± 42994",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5405663,
            "range": "± 77918",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8823588,
            "range": "± 78309",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9281335,
            "range": "± 52113",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 19984625,
            "range": "± 33917",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 57033880,
            "range": "± 139148",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 21037244,
            "range": "± 55995",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 60007570,
            "range": "± 416525",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 77919227,
            "range": "± 1177235",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 221978481,
            "range": "± 1978544",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 101,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 95,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 38,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 92,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 64,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1410,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1317,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1585,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 495,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2665,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2127,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 558,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2989,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2482,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 573,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3113,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2627,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 663,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3256,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2721,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 993,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5387,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4932,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1215,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7413,
            "range": "± 70",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8009,
            "range": "± 30",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "980306f50b78e0af63d6f6fa2fb58dcc3a56e0c8",
          "message": "fix(cli): tighten upgrade detectors and follow Cargo's target directory (#1028)\n\n* fix(cli): tighten upgrade detectors and follow Cargo's target directory\n\n- Rewrite RULLST_CLI_VERSION pins of the previous version in workflows\n  and back them up (#1008).\n- Skip comments, step names and echoed text in V13-CLI-AI-REMOVED\n  (#1014).\n- Locate Nexus .build()/.into_router() by receiver; read .gitignore\n  negations in order (#1015).\n- Count only real signed_webhook(..) arguments as registered; skip\n  workflow pins already at the target (#1019).\n- Write upgrade backups under cargo metadata's target directory and\n  accept them on --restore (#1022).\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* refactor(cli): move workflow pin finding filter into workflows and test it\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(cli): cover the 1 MiB workflow size limit\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(cli): bind upgrade backups to their project and keep outside ones private\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(cli): build the private upgrades directory without an unused mut on Windows\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(cli): cover a failed upgrades directory creation\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-19T08:51:34-03:00",
          "tree_id": "b7b3f479172bd3481d143fc6f1ad0642f56ae7d8",
          "url": "https://github.com/Rullst/Rullst/commit/980306f50b78e0af63d6f6fa2fb58dcc3a56e0c8"
        },
        "date": 1797682062133,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306521,
            "range": "± 2888",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35408,
            "range": "± 461",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3925,
            "range": "± 215",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4778,
            "range": "± 84",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1627,
            "range": "± 127",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1201233,
            "range": "± 8591",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1254711,
            "range": "± 10175",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2934540,
            "range": "± 19311",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 8326722,
            "range": "± 55023",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12635011,
            "range": "± 92317",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 13005190,
            "range": "± 83556",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 30216112,
            "range": "± 134325",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 88129263,
            "range": "± 644368",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 36439540,
            "range": "± 347448",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 105837041,
            "range": "± 1592740",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 121024928,
            "range": "± 14242511",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 346887983,
            "range": "± 1706191",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 120,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 127,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 42,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 108,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 95,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2214,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2058,
            "range": "± 48",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2569,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 797,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4029,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3202,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 904,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4547,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3849,
            "range": "± 116",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 942,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4747,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3961,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1092,
            "range": "± 40",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 5031,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4145,
            "range": "± 126",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1556,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 8019,
            "range": "± 97",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7134,
            "range": "± 98",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 2023,
            "range": "± 172",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 11260,
            "range": "± 134",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 12102,
            "range": "± 189",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "04a8f7ae13b137a6420d94e52f55ca5012146bd8",
          "message": "fix(orm): keep a cancelled BEGIN from leaking a transaction into the pool; require sqlx 0.9.1 (#1038)\n\n* fix(deps): require sqlx 0.9.1\n\nRaise the workspace sqlx and rullst-orm sqlx-core minimum to 0.9.1, whose\nPostgreSQL driver counts a transaction before sending BEGIN. Refresh the\nworkspace and fuzz lockfiles, and write sqlx 0.9.1 in generated manifests\nand the documented dependency lines.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(orm): finish a cancelled BEGIN in its own task\n\nOrm::begin_transaction runs the BEGIN round trip of a PostgreSQL or MySQL\npool in a spawned task, so dropping the caller while the server answers no\nlonger returns the connection to the pool inside an uncounted transaction.\nAdd a driver contract that cancels begin_transaction, transaction, save and\n(PostgreSQL) Pool::begin and probes the server's transaction state.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(auth): log the cause of an unavailable session registry\n\nLog the SQLx error kind, database error code and I/O error kind behind\nSessionRegistryError::Unavailable, without message, SQL or values.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(security): judge Postgres TLS locality by hostaddr\n\nSQLx 0.9.1 connects to hostaddr (from the URL or PGHOSTADDR) and keeps the\nhost name for TLS only. The verify-full rule of the mail, messaging,\nprivacy, passkey and recovery stores now treats that address as the host.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(studio): detect a SQLite statement that ended the transaction\n\nsqlx-sqlite 0.9.1 reports a rollback outside a transaction as success, so\nprobe with BEGIN before the rollback and report RollbackFailed.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* refactor(core): share the PostgreSQL hostaddr locality rule\n\nMove the hostaddr-aware locality check of the mail, passkey and recovery\nstores into a hidden rullst_core::db::postgres_host helper with unit\ntests; rullst-messaging and rullst-privacy, which do not depend on Core,\nkeep their own check.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(messaging): let a socket host decide before hostaddr in the schedules store\n\nSQLx ignores hostaddr for a Unix socket, so a socket directory from PGHOST\nwith PGHOSTADDR set stays local, as in Core and rullst-privacy. A test pins\nthe rule to rullst_core::db::postgres_host::server_is_local.\n\nCo-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>\n\n* test(orm): fill the pool before the cancelled BEGIN contract\n\nThe contract waited for an idle connection that existed only when earlier\nexercises had grown the pool to its maximum.\n\nCo-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>\n\n* docs(orm): name the MySQL call sites a cancelled BEGIN still reaches\n\nThe hostaddr fragment moves to Security and states the affected\ncombination; the session registry logs MySQL's SQLSTATE, not its error\nnumber.\n\nCo-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-20T08:14:11-03:00",
          "tree_id": "93d2a39b512910ad34b0d071e22ebf413d314f15",
          "url": "https://github.com/Rullst/Rullst/commit/04a8f7ae13b137a6420d94e52f55ca5012146bd8"
        },
        "date": 1797766907466,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1144978,
            "range": "± 1654",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30308,
            "range": "± 184",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3067,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3742,
            "range": "± 86",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1351,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 874453,
            "range": "± 6681",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 907180,
            "range": "± 12820",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2160990,
            "range": "± 8315",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6321118,
            "range": "± 7484",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9268338,
            "range": "± 30644",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9645780,
            "range": "± 19532",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 22868275,
            "range": "± 87488",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 67106671,
            "range": "± 682763",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 24716559,
            "range": "± 54822",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 72568055,
            "range": "± 160731",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 89566058,
            "range": "± 766766",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 258438264,
            "range": "± 5657270",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 103,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 102,
            "range": "± 0",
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
            "value": 90,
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
            "value": 1795,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1658,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2004,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 606,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3316,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2636,
            "range": "± 52",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 705,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3681,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3055,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 715,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3831,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3194,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 808,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3898,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3256,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1263,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6214,
            "range": "± 77",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5577,
            "range": "± 53",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1569,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8265,
            "range": "± 104",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8926,
            "range": "± 53",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "c7a6441e74a812e148c36bd8790c175a0dcb4caf",
          "message": "chore(deps): move to libsqlite3-sys 0.40 and drop the RUSTSEC-2026-0459 exception (#1039)\n\nsqlx-sqlite 0.9.1 accepts libsqlite3-sys below 0.41, so the workspace and\nfuzz lockfiles leave 0.37.0. diesel (dev-dependency of the ORM comparison\nbenchmark) moves to 2.4.1, since 2.3.14 capped libsqlite3-sys below 0.39.\nThe ignores leave deny.toml, the workflows, the release evidence audit and\nthe CI workflow cargo rullst new writes.\n\nCo-authored-by: Claude Fable 5.2 <noreply@anthropic.com>",
          "timestamp": "2026-12-20T12:11:21-03:00",
          "tree_id": "1308060700f3f163c453e01f451e8117f77e3248",
          "url": "https://github.com/Rullst/Rullst/commit/c7a6441e74a812e148c36bd8790c175a0dcb4caf"
        },
        "date": 1797780296313,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1305886,
            "range": "± 1889",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 36971,
            "range": "± 664",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3746,
            "range": "± 106",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4640,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1590,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1182931,
            "range": "± 11128",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1210391,
            "range": "± 7850",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2772963,
            "range": "± 8017",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 8045005,
            "range": "± 11288",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12283428,
            "range": "± 442084",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 12815661,
            "range": "± 109445",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 29188673,
            "range": "± 143870",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 85401806,
            "range": "± 197150",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 33390586,
            "range": "± 178100",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 97841897,
            "range": "± 238974",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 117566111,
            "range": "± 3493728",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 339021158,
            "range": "± 15401075",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 121,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 131,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 109,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 97,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2178,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2055,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2465,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 775,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3987,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3204,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 890,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4539,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3670,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 917,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4730,
            "range": "± 97",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3869,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1035,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4951,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4031,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1534,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7758,
            "range": "± 93",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6990,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1902,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 10984,
            "range": "± 153",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 11716,
            "range": "± 101",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "1e6b46dcd3d88d79f6b8af2992c4b56685cd44de",
          "message": "docs(site): qualify the benchmark wording and add the 13.1.0-rc.1 chart to the README (#1042)\n\n* docs(site): qualify the benchmark wording and drop figures from older runs\n\nThe landing card leads with the lowest speed score and says what the RAM\nafter the logins likely reflects. The minimal-row sentences say the two\nrows differ only in Server and its middleware, and that the split between\nthe stack's parts was not measured. The Hello world cost line gives the\nCPU-per-request ratio from the data instead of \"what you pay\". Removed\n\"the database usually limits speed\" and the \"real application\" framing.\nThe 13.1 note asks for a same-run comparison. The tie margin is described\nas \"cannot show a difference\". The static landing and comparison texts no\nlonger quote the 27 November and 4 December no-ping and minimal figures.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs(readme): add the 13.1.0-rc.1 benchmark chart against Axum\n\nA chart of Rullst as generated and Rullst (minimal) relative to Axum from\nRullst/Benchmarks run 50472175216, with its caption, four statements from\nthe published data and a footnote on tie margins, the connection-pool test,\nCSRF and session designs, authorship and scope. The Portuguese README gets\nthe same section. The SVGs are copies of bench/chart.py's output for that\nrun.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* chore(typos): accept wrk, the load generator the README names\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs(readme): update the benchmark chart copies with the label halo\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-20T13:38:44-03:00",
          "tree_id": "6511f4466c37a70af2d1309b4d5201c80d734e9b",
          "url": "https://github.com/Rullst/Rullst/commit/1e6b46dcd3d88d79f6b8af2992c4b56685cd44de"
        },
        "date": 1797785416605,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1305669,
            "range": "± 6439",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35339,
            "range": "± 887",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3977,
            "range": "± 206",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4921,
            "range": "± 67",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1622,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1176117,
            "range": "± 6417",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1239588,
            "range": "± 14022",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2825363,
            "range": "± 16986",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 8233550,
            "range": "± 62025",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12353112,
            "range": "± 150654",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 12921203,
            "range": "± 124851",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 29854008,
            "range": "± 218238",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 86965186,
            "range": "± 724258",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 31399925,
            "range": "± 239384",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 92986050,
            "range": "± 745861",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 118581748,
            "range": "± 922166",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 342960646,
            "range": "± 2109744",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 120,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 131,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 44,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 110,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 94,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2167,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2011,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2438,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 756,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4039,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3136,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 854,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4468,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3657,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 892,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4680,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3897,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 975,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4844,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4016,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1473,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7845,
            "range": "± 64",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6978,
            "range": "± 59",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1846,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 11043,
            "range": "± 137",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 11766,
            "range": "± 219",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "701af8d2e91a49efeeca466ef8cb5cd5dba60e9d",
          "message": "test(studio): accept a SLEEP() the MySQL server interrupted first (#1044)\n\nStudio's deadline and the server-side max_execution_time expire about\ntogether. When the server's comes first, MySQL ends SLEEP() with 1 and no\nerror, so the page is a 200 showing 1 instead of a 504.\n\nCo-authored-by: Claude Fable 5.2 <noreply@anthropic.com>",
          "timestamp": "2026-12-20T14:35:27-03:00",
          "tree_id": "cd8398bac48717d8f1b378b9bbe7e774be9c7a98",
          "url": "https://github.com/Rullst/Rullst/commit/701af8d2e91a49efeeca466ef8cb5cd5dba60e9d"
        },
        "date": 1797789100096,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1087580,
            "range": "± 1938",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 37562,
            "range": "± 344",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2710,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3354,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1099,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 825362,
            "range": "± 10980",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 858211,
            "range": "± 37960",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1855248,
            "range": "± 49942",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5371085,
            "range": "± 37271",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8704217,
            "range": "± 45822",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9141164,
            "range": "± 41307",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 18960603,
            "range": "± 26358",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 55318850,
            "range": "± 194715",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 19440304,
            "range": "± 120530",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 56357203,
            "range": "± 61952",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 75976770,
            "range": "± 531827",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 219438407,
            "range": "± 1228261",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 105,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 94,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 38,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 92,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 65,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1426,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1337,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1600,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 483,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2740,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2139,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 551,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3032,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2476,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 567,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3171,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2599,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 659,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3330,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2701,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 958,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5373,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4891,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1182,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7393,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8002,
            "range": "± 17",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "892158a78f72c281f2ab581eecf715433809b8e3",
          "message": "fix(security): rate-limit before WAF body screening and bound the screening wait (#1045)\n\n* fix(security): rate-limit before WAF body screening and bound the screening wait\n\nUnder [app] behavior = \"13.1\", Server::rate_limit decides inside the\nsecurity baseline, after secure headers and CORS and before the WAF and\nCSRF, in the static and hot-reload servers; 13.0 keeps the 13.0.0 order.\nA body over 64 KiB waits at most five seconds for a screening slot, then\ngets 503 with Retry-After: 5 (rule body-screening-busy), under every\nbehavior. The WAF's Rule enum moves to waf/rule.rs.\n\nFixes #990\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(core): compile the rate-limit placement check only where Server exists\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(core): exempt only bare health probes and check the slot deadline without a timer\n\nThe rate limiter and Traffic Shield exempt a health probe or development\npoll only when its body is empty by end of stream and its query string and\nheaders hold at most 4 KiB, under every behavior. The screening-slot\ndeadline is checked when a permit arrives instead of with\ntokio::time::timeout, so it cannot panic on a runtime without timers.\nDocs state the custom key extractor, CORS OPTIONS, burst and reset limits.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-20T18:01:25-03:00",
          "tree_id": "31420aee053257fc45297bc4bf89e2ab1a4a8102",
          "url": "https://github.com/Rullst/Rullst/commit/892158a78f72c281f2ab581eecf715433809b8e3"
        },
        "date": 1797801187586,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1146051,
            "range": "± 13707",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30348,
            "range": "± 888",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3165,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3867,
            "range": "± 74",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1322,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 893972,
            "range": "± 6825",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 929248,
            "range": "± 14965",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2217627,
            "range": "± 32512",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6505474,
            "range": "± 20327",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9960933,
            "range": "± 416632",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10108760,
            "range": "± 273487",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23465510,
            "range": "± 685029",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 68560243,
            "range": "± 983009",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 24498013,
            "range": "± 40366",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 71562406,
            "range": "± 137229",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 92415986,
            "range": "± 788431",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 266096159,
            "range": "± 6194779",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 106,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 101,
            "range": "± 0",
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
            "value": 90,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 71,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1760,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1642,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1997,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 620,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3158,
            "range": "± 70",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2651,
            "range": "± 48",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 682,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3564,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3080,
            "range": "± 149",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 716,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3740,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3241,
            "range": "± 86",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 804,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3828,
            "range": "± 189",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3289,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1194,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6169,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5680,
            "range": "± 224",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1510,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8412,
            "range": "± 236",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9200,
            "range": "± 173",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "799cc75c6e35f4e8d657371555de0bf21ec0abe4",
          "message": "feat(media): configurable operation timeout and a manual Bunny live check (#1048)\n\nAdd MediaService::with_operation_timeout (5 to 120 s, default 20 s) and\noperation_timeout; an invalid value returns the new\nMediaError::OperationTimeoutOutOfRange. The lease of a claimed intent is\nmax(45 s, timeout + 25 s), so it outlives the call that holds it; the default\nkeeps 45 s. Add the bunny_live_check example, a manual run against a dedicated\nBunny Stream test library that refuses to start without its environment, never\nprints keys or account ids and deletes what it created. Update the media guide,\nREADME, spec, public-API listing and a changelog fragment.\n\nPart of #998.\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-20T18:41:34-03:00",
          "tree_id": "19b381c010c891c7b24f46a5f922769bfc301aae",
          "url": "https://github.com/Rullst/Rullst/commit/799cc75c6e35f4e8d657371555de0bf21ec0abe4"
        },
        "date": 1797803683342,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1307369,
            "range": "± 22464",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35325,
            "range": "± 319",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3911,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4801,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1564,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1193181,
            "range": "± 15194",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1225705,
            "range": "± 7886",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2993745,
            "range": "± 12197",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 8610665,
            "range": "± 11585",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12755440,
            "range": "± 185161",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 13174081,
            "range": "± 174942",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 31367037,
            "range": "± 71502",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 91565842,
            "range": "± 311808",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 31938789,
            "range": "± 77437",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 93114873,
            "range": "± 379341",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 127961565,
            "range": "± 15932103",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 361580562,
            "range": "± 2087853",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 124,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 129,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 107,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 92,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2103,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1941,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2446,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 753,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3880,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3131,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 846,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4365,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3675,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 870,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4519,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3864,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 999,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4792,
            "range": "± 46",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4019,
            "range": "± 40",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1494,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7875,
            "range": "± 90",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7099,
            "range": "± 59",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1919,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 11015,
            "range": "± 78",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 11829,
            "range": "± 141",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "7d2263a30e60ec75fa227c1a0ac1c5e013512d47",
          "message": "docs(maintaining): require security reviews to run code and to be repeated after a redesign (#1058)\n\nCo-authored-by: Claude Fable 5.2 <noreply@anthropic.com>",
          "timestamp": "2026-12-20T19:48:40-03:00",
          "tree_id": "938aa12419f57f8ce631b4dcfec7420913245fd0",
          "url": "https://github.com/Rullst/Rullst/commit/7d2263a30e60ec75fa227c1a0ac1c5e013512d47"
        },
        "date": 1797807933098,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 945856,
            "range": "± 16432",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 26299,
            "range": "± 970",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2275,
            "range": "± 118",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2765,
            "range": "± 392",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 985,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 676724,
            "range": "± 4604",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 697720,
            "range": "± 23548",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1530762,
            "range": "± 19161",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 4172986,
            "range": "± 68486",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7174021,
            "range": "± 150087",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 7569213,
            "range": "± 154993",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 15341505,
            "range": "± 307155",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 43310147,
            "range": "± 955837",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 16740841,
            "range": "± 527763",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 48749489,
            "range": "± 1218275",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 66102221,
            "range": "± 640602",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 189590531,
            "range": "± 5669994",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 113,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 76,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 34,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 84,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 63,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1391,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1202,
            "range": "± 89",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1480,
            "range": "± 82",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 477,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2370,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 1933,
            "range": "± 108",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 516,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2594,
            "range": "± 96",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2154,
            "range": "± 148",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 541,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2658,
            "range": "± 68",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2326,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 600,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 2880,
            "range": "± 116",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2432,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 909,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4441,
            "range": "± 204",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4046,
            "range": "± 76",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1123,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6196,
            "range": "± 133",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6630,
            "range": "± 739",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "3ecc909026067e1e6db80e5fc3e9db81a6539076",
          "message": "fix(ai): narrow guardrail false positives and inspect raw HTML images (#1046)\n\n* fix(ai): narrow guardrail false positives and inspect raw HTML images\n\nMatch image labels against remote definitions by ASCII key, accept one\nideographic variation selector after an ideograph and listed subdivision\nflags, and refuse raw HTML image tags with non-local sources.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* chore(ci): exclude the generated subdivision tables from the typo check\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* chore(sonar): skip the rullst-ai copy of the subdivision table in duplication\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* chore(sonar): skip both generated subdivision tables in duplication\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* refactor(ai): split label tags without index arithmetic\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs(ai): state that HTML inspection has no opt-out and narrow the label claim\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-20T22:11:24-03:00",
          "tree_id": "c960cc5bf94d7382e3b20920a1a433a2f6c4cb35",
          "url": "https://github.com/Rullst/Rullst/commit/3ecc909026067e1e6db80e5fc3e9db81a6539076"
        },
        "date": 1797816044764,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1144901,
            "range": "± 2310",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30399,
            "range": "± 99",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3205,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3909,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1497,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 892887,
            "range": "± 5854",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 937182,
            "range": "± 4508",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2223681,
            "range": "± 5363",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6480341,
            "range": "± 21969",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9588940,
            "range": "± 183764",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9917912,
            "range": "± 59745",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23348723,
            "range": "± 40894",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 68455607,
            "range": "± 211954",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 24445809,
            "range": "± 62116",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 71777091,
            "range": "± 163612",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 91670992,
            "range": "± 849862",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 266397970,
            "range": "± 6225438",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 105,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 100,
            "range": "± 0",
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
            "value": 90,
            "range": "± 0",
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
            "value": 1789,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1662,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2028,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 602,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3186,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2622,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 684,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3562,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3034,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 721,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3815,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3182,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 813,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3849,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3233,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1208,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6208,
            "range": "± 81",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5704,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1508,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8556,
            "range": "± 177",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9197,
            "range": "± 52",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "8ab9491eb9b6b4b7749115a46f859554d9eff4ce",
          "message": "fix(studio): commit hook on the SQLite connection of /studio/sql and a precise 501 for private in-memory databases (#1057)\n\n* fix(studio): read shared in-memory SQLite in /studio/sql and refuse commits on its connection\n\nSQLite ignores SQLITE_OPEN_READONLY for a connection joining a shared\nin-memory cache opened read-write, so Studio's SQLite connection now sets a\ncommit hook that rolls back every commit. Shared in-memory databases\n(strict-sqlite sqlite::memory:, named mode=memory&cache=shared URLs) are\ncovered by the flow tests; a database private to each connection of a\nsqlx::Any pool still answers 501, with a text that says how to name it.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(studio): refuse no file URL whose mode is not memory\n\nKills the missed mutant of the mode guard in is_private_memory.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(studio): classify in-memory SQLite URLs as sqlx and SQLite share them\n\nmay_be_private follows sqlx-sqlite 0.9's URL parsing (mode=memory turns\nthe shared cache back on; form decoding; empty pairs) and SQLite's naming\n(an in-memory database is shared only by a file: URI name), refusing\nspellings it cannot model. Tests compare each verdict with two real\nconnections. Docs: table locks can make an application write fail with\n\"database is deadlocked\"; a database Studio opens first stays read-only.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs(studio): clarify the commit hook sentence and the strict-sqlite private-cache case\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-20T23:36:37-03:00",
          "tree_id": "c9141ca503a91d531cf90aec3d829643364a52a8",
          "url": "https://github.com/Rullst/Rullst/commit/8ab9491eb9b6b4b7749115a46f859554d9eff4ce"
        },
        "date": 1797821476343,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1368517,
            "range": "± 6283",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 47494,
            "range": "± 321",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3314,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4110,
            "range": "± 40",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1383,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1088146,
            "range": "± 6087",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1136863,
            "range": "± 3802",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2427983,
            "range": "± 6060",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6990024,
            "range": "± 14581",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 11527647,
            "range": "± 43160",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 12039627,
            "range": "± 89169",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 25467234,
            "range": "± 169459",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 74331915,
            "range": "± 268186",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 27704418,
            "range": "± 348042",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 80354812,
            "range": "± 261784",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 102685835,
            "range": "± 644856",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 296241245,
            "range": "± 1673446",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 137,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 116,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 49,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 120,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 85,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1839,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1716,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2064,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 625,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3432,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2738,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 706,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3813,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3211,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 725,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4046,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3371,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 834,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4185,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3470,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1220,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6769,
            "range": "± 194",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6153,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1493,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 9340,
            "range": "± 72",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 10172,
            "range": "± 65",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "b1f83b4a4bddd052062ecc3104c9f27c8b0dddeb",
          "message": "feat(orm): make the single-statement save opt-in and add [database] pool settings (#1063)\n\n* feat(orm): make the single-statement save opt-in and add [database] pool settings\n\nThe single-statement save of 13.1.0-rc.1 turned on whenever the query\ntimeout was 0, a 13.0 setting. It now also needs\nOrm::set_single_statement_save(true); without it every save keeps its\ntransaction. [app] behavior does not enable it.\n\nAdd opt-in [database] max_connections and query_timeout_secs, validated\nat start-up and applied by Server and Artisan through\nOrmConfig::with_max_connections and OrmConfig::with_query_timeout_secs.\ndeploy:doctor knows both keys.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(core): allow expect in the database settings tests\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* feat(core): add [database] single_statement_save and document key precedence\n\nThe single-statement save can now also be enabled from Rullst.toml,\napplied with the other pool settings where Core starts the pool\n(OrmConfig::with_single_statement_save). Spec and ORM guide state the\nprecedence of all three keys and that the database's own connection\nlimit bounds max_connections.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-21T03:35:32-03:00",
          "tree_id": "e8b1ad4f09f7580ba3d6c3b61ee60158fad1c344",
          "url": "https://github.com/Rullst/Rullst/commit/b1f83b4a4bddd052062ecc3104c9f27c8b0dddeb"
        },
        "date": 1797837321559,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145566,
            "range": "± 2495",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30333,
            "range": "± 625",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3194,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4052,
            "range": "± 162",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1357,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 928622,
            "range": "± 8120",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 967621,
            "range": "± 3421",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2193519,
            "range": "± 12451",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6361622,
            "range": "± 132930",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 10050152,
            "range": "± 261830",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10538906,
            "range": "± 210227",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23109904,
            "range": "± 62972",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 67357464,
            "range": "± 170901",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 24138598,
            "range": "± 45820",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 70474325,
            "range": "± 418492",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 90816739,
            "range": "± 796731",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 262877804,
            "range": "± 980726",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 106,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 104,
            "range": "± 2",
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
            "value": 95,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 71,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1774,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1653,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2038,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 598,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3214,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2625,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 681,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3614,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3023,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 704,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3727,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3232,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 798,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3828,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3280,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1206,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6062,
            "range": "± 117",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5520,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1499,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8269,
            "range": "± 267",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8959,
            "range": "± 792",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "74dbc44aa5f00d4877a3c59f49f7e9afa7fb1f2a",
          "message": "fix(orm): close a returned MySQL connection that does not settle within 5 s (#1065)\n\n* fix(orm): close a returned MySQL connection whose pending answers do not arrive within 5 s\n\nA statement dropped inside a transaction during its first prepare leaves\nSQLx's MySQL driver (0.9.1) out of step: the queued ROLLBACK waits for\npackets the server never sends, and SQLx's release ping waits with no\nlimit, so the connection never returns to the pool. The Orm::init* pool's\nafter_release hook now reads those answers first, within 5 s, and makes\nthe pool close the connection on timeout.\n\nThe cancelled-BEGIN driver contract gains a deterministic case for that\nwindow (it failed on MySQL before this change) and retries an acquire\nthat hit the pool's 10 s acquire timeout within its 30 s budget.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs(orm): state when the MySQL release limit fires and re-check flush on SQLx updates\n\nThe 5 s limit fires only while owed answers stop arriving; answers that\nkeep arriving are read to the end and the connection reused, as before.\nA cancelled statement still running after 5 s has its connection closed.\nMAINTAINING.md asks to re-check the doc(hidden) Connection::flush on\nevery SQLx update.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-21T05:13:52-03:00",
          "tree_id": "7f87677526ed0f4af61becb64bf58d8fbc94ee61",
          "url": "https://github.com/Rullst/Rullst/commit/74dbc44aa5f00d4877a3c59f49f7e9afa7fb1f2a"
        },
        "date": 1797843110473,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1144988,
            "range": "± 1824",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30380,
            "range": "± 1239",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3190,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3939,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1335,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 929839,
            "range": "± 4392",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 955114,
            "range": "± 7475",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2184310,
            "range": "± 7509",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6385998,
            "range": "± 37963",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9954334,
            "range": "± 97916",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10223270,
            "range": "± 60271",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23095232,
            "range": "± 28133",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 67461548,
            "range": "± 79125",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 24108130,
            "range": "± 312193",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 70507603,
            "range": "± 68139",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 90376486,
            "range": "± 954052",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 263072291,
            "range": "± 1027754",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 107,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 103,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 36,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 92,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 73,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1743,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1651,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2030,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 599,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3230,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2612,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 679,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3630,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3041,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 707,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3761,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3195,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 812,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3875,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3278,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1210,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6087,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5555,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1491,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8269,
            "range": "± 58",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8927,
            "range": "± 101",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "d7573f108d547ef76f0127e44c7d0d7f88bf4ba6",
          "message": "fix(cli): keep the unix-only Instant import inside the rustfmt stub tests (#1069)\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-21T07:06:45-03:00",
          "tree_id": "5f41b20868f14658248b410ce131b4d7b3108054",
          "url": "https://github.com/Rullst/Rullst/commit/d7573f108d547ef76f0127e44c7d0d7f88bf4ba6"
        },
        "date": 1797848946898,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1305465,
            "range": "± 3229",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35260,
            "range": "± 563",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3975,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4894,
            "range": "± 63",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1633,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1217663,
            "range": "± 9903",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1270103,
            "range": "± 15733",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2837656,
            "range": "± 12795",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 8250546,
            "range": "± 73676",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12536211,
            "range": "± 51377",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 13128045,
            "range": "± 52709",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 29588721,
            "range": "± 91129",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 87215575,
            "range": "± 205431",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 31355628,
            "range": "± 79849",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 92289911,
            "range": "± 133114",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 118700026,
            "range": "± 1025814",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 346053789,
            "range": "± 1599060",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 128,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 133,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 44,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 109,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 93,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2177,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2021,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2466,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 767,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4078,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3280,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 863,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4516,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3839,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 896,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4849,
            "range": "± 129",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 4175,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1014,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 5157,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4356,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1572,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7917,
            "range": "± 66",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7119,
            "range": "± 85",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1929,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 11200,
            "range": "± 328",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 11843,
            "range": "± 201",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "05a120ca5fe171404f36815b58bc042b2393cc5f",
          "message": "feat(cli): report the 13.1 changes that still build in cargo rullst upgrade (#1067)\n\n* feat(cli): report the 13.1 changes that still build in cargo rullst upgrade\n\nAdd review rules for the RUSTSEC-2026-0459 audit exception and an old\nlibsqlite3-sys, the dropped worker handle and Ctrl+C-only shutdown that\n13.0 printed or taught, and the AI guardrail, OpenAI-compatible\ntruncation, SMTP/SES mock and Studio/Nexus local-access changes. Read\n[app] behavior from every workspace package and name an unreadable\nRullst.toml instead of omitting the section.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(cli): keep panic calls out of the upgrade rule fixtures\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(cli): flag libsqlite3-sys ranges that stop below 0.39 and follow worker handle bindings\n\n- requirement_below_fix flags a requirement when one comparator admits only\n  versions below 0.39 (`<0.39`, `>=0.30, <=0.38.9`, `0.38.*`).\n- V13-WORKER-HANDLE-DROPPED follows names bound to start_workers, a worker's\n  run() or a WorkerHandle, and falls back to the receiver name.\n- The behavior line names the readable files next to the unreadable ones.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-21T07:38:33-03:00",
          "tree_id": "d0b686eec38f593b7e252beb5519a408adb4ab7d",
          "url": "https://github.com/Rullst/Rullst/commit/05a120ca5fe171404f36815b58bc042b2393cc5f"
        },
        "date": 1797850766640,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1305425,
            "range": "± 3476",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 36459,
            "range": "± 840",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3978,
            "range": "± 132",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4911,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1626,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1259765,
            "range": "± 4790",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1307429,
            "range": "± 10573",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2956758,
            "range": "± 6881",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 8558119,
            "range": "± 32959",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 13118701,
            "range": "± 55673",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 13761431,
            "range": "± 182264",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 32171675,
            "range": "± 225483",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 91977595,
            "range": "± 1851108",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 32092636,
            "range": "± 63391",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 93660910,
            "range": "± 76236",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 124880557,
            "range": "± 635082",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 361173598,
            "range": "± 2310230",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 122,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 129,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 111,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 96,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2152,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1972,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2417,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 773,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3942,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3200,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 862,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4423,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3714,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 910,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4635,
            "range": "± 160",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3891,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1005,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4838,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3974,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1497,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7777,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7051,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1869,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 10975,
            "range": "± 81",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 11771,
            "range": "± 66",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "name": "@venelouis",
            "username": "venelouis",
            "email": "37526748+venelouis@users.noreply.github.com"
          },
          "committer": {
            "name": "GitHub",
            "username": "web-flow",
            "email": "noreply@github.com"
          },
          "id": "9c9708d93a9676b94cef6436b98db6c5d7e0d1b0",
          "message": "fix(core): show dev panic details only to requests the telemetry rule treats as local (#1071)\n\n* fix(core): show dev panic details only to requests the telemetry rule treats as local\n\nThe panic page checked only the peer address. It now uses\ndev_telemetry::is_local, as GET /_rullst/errors/{id} does; other requests\nget a short 500 page with the error id.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs(core): note that a router served without connect information shows dev panic details\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-21T11:36:36Z",
          "url": "https://github.com/Rullst/Rullst/commit/9c9708d93a9676b94cef6436b98db6c5d7e0d1b0"
        },
        "date": 1797856421939,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 931905,
            "range": "± 8704",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 29400,
            "range": "± 573",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2240,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2755,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 895,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 682136,
            "range": "± 3455",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 717076,
            "range": "± 7398",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1381476,
            "range": "± 29923",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 3935508,
            "range": "± 97340",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7608184,
            "range": "± 94469",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 8007074,
            "range": "± 108874",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 14919557,
            "range": "± 662331",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 42914092,
            "range": "± 474477",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 16198204,
            "range": "± 279767",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 45946990,
            "range": "± 1026454",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 61454796,
            "range": "± 704785",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 170624563,
            "range": "± 2115452",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 91,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 71,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 30,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 77,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 59,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1301,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1144,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1398,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 456,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2319,
            "range": "± 71",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 1915,
            "range": "± 268",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 502,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2492,
            "range": "± 185",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2081,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 518,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2644,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2200,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 557,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 2727,
            "range": "± 138",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2229,
            "range": "± 253",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 908,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4117,
            "range": "± 104",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 3888,
            "range": "± 172",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1148,
            "range": "± 93",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 5819,
            "range": "± 130",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6250,
            "range": "± 93",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "d94f5391ee28c6b0adb594c6c831fb48ab68cf54",
          "message": "fix(ai): judge every target after an image in its paragraph (#1068)\n\n* fix(ai): judge every target after an image in its paragraph\n\nRead the paragraph rule apart from the pairing readings: every `]`\nafter an image up to a blank line, white space before `(` allowed,\nspans not hiding targets, and an image in a code span skipped only when\nMarkdown.pl and markdown-js pair that span alike. Model both renderers\nin the property test.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(ai): pin the paragraph reading's code span and gap rules\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(ai): a line ending in white space continues the paragraph\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(ai): read separators, format characters and list-removed blank lines in run-on images\n\nCount U+001C to U+001F as gap, pair code spans from the start of the\ntext, end a span line at U+2028/U+2029, and run the bracket reader on\nthe text as written too. Pin the narrower paragraph shapes and rename\nthe renderer test; extend the property generator.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(ai): read U+0002 and U+0003 as white space before an image target\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-21T12:12:30-03:00",
          "tree_id": "585f61cfc2b0b167e11b06e7342a31a4661988f7",
          "url": "https://github.com/Rullst/Rullst/commit/d94f5391ee28c6b0adb594c6c831fb48ab68cf54"
        },
        "date": 1797868716379,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306985,
            "range": "± 2392",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 36648,
            "range": "± 986",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3974,
            "range": "± 101",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4829,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1611,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1245889,
            "range": "± 10123",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1295760,
            "range": "± 8701",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2882622,
            "range": "± 22058",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 8343639,
            "range": "± 23376",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 14251177,
            "range": "± 199767",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 14678098,
            "range": "± 99591",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 30348964,
            "range": "± 158446",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 88333657,
            "range": "± 515846",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 32279618,
            "range": "± 191509",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 93922071,
            "range": "± 525667",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 120720673,
            "range": "± 1136729",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 345386504,
            "range": "± 2703266",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 124,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 129,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 48,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 129,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 96,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2429,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2274,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2734,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 853,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4368,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3429,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 944,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4861,
            "range": "± 90",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3960,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 977,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 5042,
            "range": "± 84",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 4189,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1122,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 5273,
            "range": "± 83",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4291,
            "range": "± 63",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1619,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7881,
            "range": "± 161",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7202,
            "range": "± 142",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 2088,
            "range": "± 78",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 11332,
            "range": "± 218",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 12083,
            "range": "± 178",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "014c19c1b4cb4dd0fff1d61f6d09762846847656",
          "message": "feat(cli): run Server's Rullst.toml start-up checks in cargo rullst doctor (#1077)\n\n* feat(cli): run Server's Rullst.toml start-up checks in cargo rullst doctor\n\n- doctor fails config.rullst_toml with the error start-up stops on: parse\n  (journal mode included), [database], [security] and [server] limits,\n  through Core's RullstConfig::validate and the new ServerConfig::validate.\n- Warns on unknown [server] keys and on single_statement_save = true while\n  the query timeout is on.\n- Checks the workspace root's and each member's Rullst.toml, also from a\n  virtual workspace root, and names a file it cannot read.\n- The environment check follows Server's precedence, reads [app].env and\n  warns when 13.1 behavior has no environment.\n- Core: ServerConfig::validate, ServerConfig::unknown_keys and\n  ConfigError::InvalidServerConfiguration; Limits::resolve shares the range\n  checks.\n\nFixes #1051\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(cli): accept Core's own journal-mode parse error when it is built with the ORM\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-21T14:26:00-03:00",
          "tree_id": "726518904190480fd8cd2a150a1812bf1f700f05",
          "url": "https://github.com/Rullst/Rullst/commit/014c19c1b4cb4dd0fff1d61f6d09762846847656"
        },
        "date": 1797875072501,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 940529,
            "range": "± 15239",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 25069,
            "range": "± 1345",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2236,
            "range": "± 94",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2720,
            "range": "± 58",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 929,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 654363,
            "range": "± 10011",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 692084,
            "range": "± 17673",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1418166,
            "range": "± 54962",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 3977808,
            "range": "± 217909",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7281711,
            "range": "± 127032",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 8164851,
            "range": "± 463131",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 15133808,
            "range": "± 448233",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 43726617,
            "range": "± 1351707",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 16126118,
            "range": "± 387530",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 47515486,
            "range": "± 1344450",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 64231187,
            "range": "± 816136",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 174973454,
            "range": "± 2239679",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 90,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 72,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 32,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 82,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1313,
            "range": "± 64",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1130,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1434,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 454,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2280,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 1847,
            "range": "± 66",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 499,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2594,
            "range": "± 93",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2172,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 525,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2610,
            "range": "± 76",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2203,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 581,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 2872,
            "range": "± 75",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2297,
            "range": "± 121",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 856,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4187,
            "range": "± 231",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 3767,
            "range": "± 125",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1072,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 5906,
            "range": "± 275",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6386,
            "range": "± 155",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "7f3069055f979f47a0a7939c1740bf0580138e39",
          "message": "fix(core): cap each write of the limited server loop at 256 KiB for Windows (#1078)\n\n* fix(core): cap each write of the limited server loop at 256 KiB for Windows\n\nWindows takes a whole non-blocking send while the send buffer is not\nfull, so a large response body was taken at once: the write-stall limit\nnever started and the connection freed its place with the response still\nbuffered. The body-deadline loopback test accepts a reset instead of the\n408 on Windows, where a reset discards received data; documented.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(core): pin the documented 256 KiB write cap\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-21T16:26:14-03:00",
          "tree_id": "66b24a84b74457396f06a4ceabcb392f414984a9",
          "url": "https://github.com/Rullst/Rullst/commit/7f3069055f979f47a0a7939c1740bf0580138e39"
        },
        "date": 1797885584767,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306519,
            "range": "± 1694",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35830,
            "range": "± 136",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3944,
            "range": "± 90",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4880,
            "range": "± 86",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1610,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1252590,
            "range": "± 12829",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1304325,
            "range": "± 4549",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2700584,
            "range": "± 16031",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7961628,
            "range": "± 47794",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 13089754,
            "range": "± 80118",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 13633211,
            "range": "± 50435",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 28355209,
            "range": "± 208711",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 84047105,
            "range": "± 599976",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 30440235,
            "range": "± 214632",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 90761203,
            "range": "± 776298",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 113425847,
            "range": "± 879241",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 332771680,
            "range": "± 2452941",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 121,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 135,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 110,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 98,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2203,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2056,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2511,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 793,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4089,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3267,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 875,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4562,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3806,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 915,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4781,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 4003,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1041,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 5061,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4164,
            "range": "± 326",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1591,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7840,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7080,
            "range": "± 60",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1975,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 11085,
            "range": "± 117",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 11797,
            "range": "± 65",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "cc8757f63101027b59244bef45bc89a0ed0f62f4",
          "message": "feat(core): add the MachineCaller extractor and use it in generated API handlers (#1081)\n\n* feat(core): add the MachineCaller extractor and use it in generated API handlers\n\nA handler argument that answers 401 (WWW-Authenticate: Bearer, no-store,\nfixed body, access-log layer machine-caller) unless a registered machine\nendpoint authenticated the request, so a JSON write route missing from\nmachine_endpoints() fails closed instead of accepting a self-chosen CSRF\npair. The Blank JSON API starter and make:controller --api write handlers\ntake it.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(core): keep the MachineCaller fixture routes unparameterized for the IDOR audit\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(core): send the Bearer challenge from the machine layer's 401 and correct the MachineCaller docs\n\nThe machine-endpoint 401 now carries WWW-Authenticate: Bearer like\nMachineCallerRejection. Docs: apply the baseline to the outermost router,\nthe proof names the path the request arrived with, add the argument only\nto handlers of registered routes; the make:controller --api hint no longer\nlimits registration to staging and production.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-21T19:21:15-03:00",
          "tree_id": "1a065d1ccce4a7d78c0386a66662d57b0dab644b",
          "url": "https://github.com/Rullst/Rullst/commit/cc8757f63101027b59244bef45bc89a0ed0f62f4"
        },
        "date": 1797893817307,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 998904,
            "range": "± 73380",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 31832,
            "range": "± 367",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2343,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2833,
            "range": "± 83",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 982,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 691123,
            "range": "± 16716",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 724663,
            "range": "± 4563",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1446563,
            "range": "± 11021",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 4067771,
            "range": "± 116722",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7758721,
            "range": "± 228712",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 8522738,
            "range": "± 148245",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 15515100,
            "range": "± 231569",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 44662693,
            "range": "± 979678",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 18322034,
            "range": "± 156412",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 51786327,
            "range": "± 258926",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 65355699,
            "range": "± 629023",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 185296696,
            "range": "± 2126297",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 105,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 78,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 34,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 85,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 66,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1343,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1161,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1468,
            "range": "± 91",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 472,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2471,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 1975,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 506,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2663,
            "range": "± 90",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2231,
            "range": "± 197",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 512,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2784,
            "range": "± 237",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2339,
            "range": "± 302",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 585,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 2951,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2409,
            "range": "± 63",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 941,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4398,
            "range": "± 61",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4008,
            "range": "± 352",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1175,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6034,
            "range": "± 129",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6524,
            "range": "± 164",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "070fe38dacb70fbfddb30422f6bb4e515f3ea985",
          "message": "feat(cli): give the generated credential limit a share per IPv6 /48 (#1084)\n\nThe credential_rate_limit of cargo rullst auth, the SaaS starter and the\nLMS example takes the client's budget, then a share for each IPv6 /48\n(120 a minute), and answers the framework's 429 beyond either. Adds the\nV13-CREDENTIAL-NETWORK-LIMIT review rule, a generated-project contract\nand docs.\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-21T20:40:02-03:00",
          "tree_id": "4363617cba182bf8fd3cfec24dc6b72329474a6e",
          "url": "https://github.com/Rullst/Rullst/commit/070fe38dacb70fbfddb30422f6bb4e515f3ea985"
        },
        "date": 1797899928863,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1475816,
            "range": "± 2378",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 39033,
            "range": "± 666",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 4192,
            "range": "± 155",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 5078,
            "range": "± 46",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1698,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1198810,
            "range": "± 9230",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1242124,
            "range": "± 9410",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2768860,
            "range": "± 6502",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 8081755,
            "range": "± 39861",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12782475,
            "range": "± 304087",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 13243439,
            "range": "± 127633",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 29384470,
            "range": "± 93660",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 85500801,
            "range": "± 208548",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 31532654,
            "range": "± 94138",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 92264541,
            "range": "± 312935",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 115737969,
            "range": "± 782204",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 331980109,
            "range": "± 1547115",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 143,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 130,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 46,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 116,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 123,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2248,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2075,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2576,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 779,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4112,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3325,
            "range": "± 52",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 871,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4568,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3877,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 905,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4757,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 4044,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1029,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4940,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4262,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1502,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 8064,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7308,
            "range": "± 67",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1876,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 10979,
            "range": "± 122",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 11574,
            "range": "± 235",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "901c61438bfc7b6e088b3c08f7157a470a38c05e",
          "message": "feat(core): stream SQLite backup snapshots and lift the 256 MiB cap (#1059)\n\n* feat(core): stream SQLite backup snapshots and lift the 256 MiB cap\n\nBackups hash and upload the VACUUM INTO copy in 64 KiB buffers; restores\nwrite the download to their temporary file as it arrives, hashing on the\nblocking pool. S3/R2 PUTs are signed with the precomputed SHA-256, and\nsnapshots above 5 GiB go in parts with storage-multipart. Blocking jobs stop\nat the next chunk when their future is dropped and remove their file; a\ndropped upload in parts is aborted.\n\nmax_backup_bytes has no ceiling (default 64 MiB); backups check the pages\nin use before VACUUM INTO, restores check the recorded size before the\ndownload. Free space is checked before writing (statvfs,\nGetDiskFreeSpaceExW): new SqliteBackupError::InsufficientSpace.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(core): refresh fuzz lockfiles and move streamed copies out of async bodies\n\nThe new direct libc dependency of rullst-core is recorded in the fuzz\nlockfiles. The download copy and a test's polling loop move into plain\nfunctions run by the blocking job.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(core): cover the mutants the streamed snapshot diff left alive\n\nBoundary tests for the mock and live download limits and the free-space\ncheck, a transport failure kept apart from a changed file, the request\nbody's length and end, and a head recorded from small reads (now sliced\nwith saturating_sub). Variants compiled only without storage-multipart or\noff Linux are skipped by the all-features Linux campaign. Bunny, dropped\nand malformed-answer tests move to stream_more_tests.rs.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(core): skip the upload size check's delegation in all-features mutation runs\n\nWith storage-multipart, which the campaign always enables, every\ndestination accepts any size, so replacing the delegation with Ok(()) is\nequivalent there; the refusing build is covered by its own test.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(core): state what early answers and runtime shutdown leave, test the mock capacity\n\nThe spec no longer says a partial object never gets a record: a server\nthat answers before the whole body arrived can leave one, which a default\nrestore refuses. A dropped upload in parts is not aborted during runtime\nshutdown or during the abort after a failed part; the lifecycle rule\nremoves those parts. fits_mock is tested with sparse files instead of\nbeing skipped.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(core): let the last cancelled-restore attempt finish on a slow runner\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(core): remove a cancelled restore's temporary file on Windows after SQLite closes it\n\nA restore dropped during PRAGMA integrity_check or the WAL switch dropped\nits cleanup guard while SQLite still held the staged file open, and\nWindows refuses to delete an open file. The checks now run in a task that\nowns the guard, so it is dropped only after the connections are closed.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-22T03:34:24-03:00",
          "tree_id": "89a5b05de7fb3da4c17a76f34432351cbdeb1c07",
          "url": "https://github.com/Rullst/Rullst/commit/901c61438bfc7b6e088b3c08f7157a470a38c05e"
        },
        "date": 1797922950605,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1097605,
            "range": "± 4358",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35925,
            "range": "± 170",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2614,
            "range": "± 86",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3256,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1088,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 825517,
            "range": "± 18887",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 869856,
            "range": "± 27846",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1806442,
            "range": "± 61166",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5086667,
            "range": "± 98790",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8427046,
            "range": "± 13798",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 8999709,
            "range": "± 75131",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 18635786,
            "range": "± 86049",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 53688697,
            "range": "± 297548",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 21392593,
            "range": "± 82306",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 63138915,
            "range": "± 253110",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 72709597,
            "range": "± 832695",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 207441134,
            "range": "± 1923626",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 109,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 98,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 38,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 93,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 69,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1482,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1346,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1633,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 492,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2721,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2179,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 557,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3053,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2574,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 567,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3213,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2705,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 659,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3343,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2768,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 958,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5270,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4878,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1169,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7377,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 7779,
            "range": "± 31",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "d8ecb27b4269f2587fecaee4ccd6a6d7354bdbb9",
          "message": "perf(core): screen large request heads off the worker; shield before the WAF under 13.1 (#1073)\n\n* perf(core): screen large request heads off the worker; shield before the WAF under 13.1\n\n- A head whose path, query, User-Agent, Referer and cookies exceed 64 KiB\n  is screened on the blocking pool with the large-body permits and wait;\n  verdicts unchanged (new module security/waf/head.rs).\n- Under [app] behavior = \"13.1\", Server::shield admits inside the security\n  baseline before the rate limiter, the WAF and CSRF (BaselineAdmission);\n  the active-request guard is held around the inner checks and routes.\n  Under \"13.0\" the order is unchanged.\n- Shield admission extracted from backpressure_middleware (admit,\n  ShieldRefusal); spec, security layers, migration guide and upgrade\n  report updated.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(core): accept a reset after the early shed answer on Windows loopback\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs(core): note slow bodies count as active under the 13.1 shield order\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs(core): a request Traffic Shield sheds takes no limiter token under 13.1\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-22T06:42:48-03:00",
          "tree_id": "02ab84eb846827879e04b3c523d4bd2795739af0",
          "url": "https://github.com/Rullst/Rullst/commit/d8ecb27b4269f2587fecaee4ccd6a6d7354bdbb9"
        },
        "date": 1797934837371,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 975269,
            "range": "± 112465",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 31149,
            "range": "± 2888",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2198,
            "range": "± 111",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2692,
            "range": "± 60",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 977,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 681250,
            "range": "± 4933",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 671910,
            "range": "± 15510",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1386541,
            "range": "± 55744",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 3879119,
            "range": "± 211212",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7031050,
            "range": "± 261385",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 7219730,
            "range": "± 109557",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 14127780,
            "range": "± 974093",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 40798530,
            "range": "± 637460",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 15846443,
            "range": "± 792295",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 50574354,
            "range": "± 984825",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 58565188,
            "range": "± 793583",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 168375269,
            "range": "± 1513164",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 93,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 78,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 32,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 81,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 68,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1375,
            "range": "± 263",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1216,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1434,
            "range": "± 350",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 466,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2446,
            "range": "± 114",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 1987,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 491,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2665,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2259,
            "range": "± 185",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 511,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2776,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2347,
            "range": "± 98",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 588,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 2883,
            "range": "± 218",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2402,
            "range": "± 88",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 892,
            "range": "± 46",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4341,
            "range": "± 182",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 3934,
            "range": "± 167",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1096,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 5973,
            "range": "± 596",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6439,
            "range": "± 83",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "0b626f448a00de7ee2639226c51a9b329ee0cf27",
          "message": "fix(cli): count the credential limit's checks only where it reaches them (#1102)\n\nV13-CREDENTIAL-NETWORK-LIMIT counted check_and_consume calls file-wide,\nso a 13.0 controller with two unrelated checks was not reported. Count\nonly the checks in credential_rate_limit and the functions of the file\nit calls. Note that a client refused by a used-up /48 share still spends\nits own attempt.\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-22T12:02:03-03:00",
          "tree_id": "3df6bb77c826116715b4b0096b4fc9937d7f6af2",
          "url": "https://github.com/Rullst/Rullst/commit/0b626f448a00de7ee2639226c51a9b329ee0cf27"
        },
        "date": 1797958168632,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1144863,
            "range": "± 1969",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30282,
            "range": "± 623",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3052,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3725,
            "range": "± 87",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1381,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 865333,
            "range": "± 2512",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 920120,
            "range": "± 5878",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2014272,
            "range": "± 12811",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6003006,
            "range": "± 41870",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9444195,
            "range": "± 378962",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10060234,
            "range": "± 212874",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 21158884,
            "range": "± 51825",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 63095406,
            "range": "± 391894",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 24264313,
            "range": "± 86388",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 75934314,
            "range": "± 503329",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 83646513,
            "range": "± 329013",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 246118114,
            "range": "± 1248861",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 103,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 100,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 36,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 97,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 79,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1812,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1635,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1973,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 613,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3362,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2746,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 689,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3633,
            "range": "± 48",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3031,
            "range": "± 40",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 708,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3741,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3179,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 792,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3891,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3243,
            "range": "± 76",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1210,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5925,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5545,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1511,
            "range": "± 70",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8208,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8747,
            "range": "± 32",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "42fb6b057b80b0a3eed1d9953378255207f36bef",
          "message": "fix(cli): mark reviewed generated code, drop the empty rullst.db and polish consumers (#1110)\n\n* fix(cli): mark reviewed generated code, drop the empty rullst.db and polish consumers\n\n- Starters and make:* generators mark lines that already follow an upgrade\n  review rule; a test runs upgrade --all-rules on fresh starters and on a\n  SaaS starter after every code generator.\n- make:oauth puts the Apple callback on its own marked line of\n  csrf_signed_webhook_paths and prints the trusted_proxies and start-budget\n  note.\n- SQLite starters no longer write an empty rullst.db.\n- Privacy consumers write rullst-privacy with version_requirement and name\n  the expected requirement and cargo rullst upgrade when it differs.\n- A failed consumer write removes the empty directories it created.\n- SERVER_FUNCTIONS_REMOVED guidance names rullst::extract::Json.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs(changelog): name the marked Apple callback line\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(cli): recognize the Apple callback by its path and keep one prerelease pin rule\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(cli): list only missing directories as created\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ci): run the workspace test shards on bash 3.2\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(cli): format only the generated project\n\n`cargo fmt --all` also passed every file of the path dependencies, which\nexceeds the length of a Windows command line.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-22T19:43:43-03:00",
          "tree_id": "530c153cd56d40bc4608550bc20b700aaf3f24ad",
          "url": "https://github.com/Rullst/Rullst/commit/42fb6b057b80b0a3eed1d9953378255207f36bef"
        },
        "date": 1797980880598,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145410,
            "range": "± 5098",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30394,
            "range": "± 636",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3052,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3710,
            "range": "± 341",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1356,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 856240,
            "range": "± 5909",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 892575,
            "range": "± 15141",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2032639,
            "range": "± 7868",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5931934,
            "range": "± 51550",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9012795,
            "range": "± 38170",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9486993,
            "range": "± 89726",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 21450943,
            "range": "± 59310",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 62888068,
            "range": "± 153253",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 24088174,
            "range": "± 30684",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 73360899,
            "range": "± 252305",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 84055538,
            "range": "± 709042",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 241837176,
            "range": "± 1236792",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 103,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 100,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 36,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 95,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 77,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1797,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1637,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1972,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 599,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3472,
            "range": "± 192",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2847,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 680,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3627,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3034,
            "range": "± 59",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 713,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3766,
            "range": "± 156",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3259,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 811,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3852,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3319,
            "range": "± 160",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1225,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6062,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5559,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1494,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8255,
            "range": "± 89",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8862,
            "range": "± 32",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "97a0d4ef4767a08c6f64f3a1ee92dd39aa013079",
          "message": "test: wait for a cancelled download's job; cover outbox views and the Studio SQL guard (#1128)\n\n* test(studio): cover empty literals and a leading operator in the SQL guard\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(core): wait for the cancelled download's job before looking for its file\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm): enqueue outbox events through a view on PostgreSQL\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-22T20:54:01-03:00",
          "tree_id": "ba6b40b76543c3acd875aec98e54cd61b1b06ee5",
          "url": "https://github.com/Rullst/Rullst/commit/97a0d4ef4767a08c6f64f3a1ee92dd39aa013079"
        },
        "date": 1797984519379,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 938043,
            "range": "± 24909",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 24730,
            "range": "± 1027",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2126,
            "range": "± 64",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2523,
            "range": "± 82",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1000,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 648101,
            "range": "± 3625",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 678350,
            "range": "± 4412",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1339536,
            "range": "± 6882",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 3875223,
            "range": "± 23332",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7493188,
            "range": "± 427636",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 7897295,
            "range": "± 66736",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 13993119,
            "range": "± 446979",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 40849033,
            "range": "± 310869",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 16723625,
            "range": "± 381785",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 50052780,
            "range": "± 1092450",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 59158687,
            "range": "± 626949",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 170082800,
            "range": "± 2380201",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 91,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 78,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 31,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 78,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 62,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1350,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1168,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1419,
            "range": "± 79",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 450,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2318,
            "range": "± 171",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 1928,
            "range": "± 119",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 496,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2467,
            "range": "± 76",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2146,
            "range": "± 70",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 517,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2595,
            "range": "± 61",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2275,
            "range": "± 53",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 568,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 2762,
            "range": "± 76",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2357,
            "range": "± 105",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 836,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4213,
            "range": "± 144",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 3902,
            "range": "± 82",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1110,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 5952,
            "range": "± 156",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6355,
            "range": "± 359",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "93de7a7d23f1d3ba5a7b632614d695f8559a2669",
          "message": "fix(iot,labs,media): resume an interrupted OTA commit, bound receiver refusals, page Labs cleanup, retry unsent creates (#1112)\n\n* fix(iot): resume an OTA update whose counter was committed before a power loss\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(iot): let the telemetry receiver's tracked-device bound be set\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(labs): fence later lost jobs past a full page of unconfirmed cleanups\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(media): send a create again when its connection never opened\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(media): refuse to release an unsent create another lease holds\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(iot): refuse a committed digest whose counter was not stored\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(iot): refuse a device at the tracked-device bound without a scan\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(labs): say that a cleanup page walk starts with None\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(iot): refuse an OTA commit retry when the store recorded another image\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ci): run the workspace test shards on bash 3.2\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(cli): format only the generated project\n\n`cargo fmt --all` also passed every file of the path dependencies, which\nexceeds the length of a Windows command line.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(cli): format only the generated project\n\n`cargo fmt --all` also passed every file of the path dependencies, which\nexceeds the length of a Windows command line.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-22T22:03:34-03:00",
          "tree_id": "e04df5a4e3d747d09e1f492cdcd629ec075a298b",
          "url": "https://github.com/Rullst/Rullst/commit/93de7a7d23f1d3ba5a7b632614d695f8559a2669"
        },
        "date": 1797988543722,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306299,
            "range": "± 2601",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 37358,
            "range": "± 253",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3853,
            "range": "± 176",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4672,
            "range": "± 132",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1618,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1180473,
            "range": "± 15272",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1216020,
            "range": "± 15037",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2610413,
            "range": "± 23153",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7617548,
            "range": "± 15372",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12095548,
            "range": "± 175333",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 12641274,
            "range": "± 192852",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 27344574,
            "range": "± 208892",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 81002231,
            "range": "± 788160",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 31939767,
            "range": "± 179222",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 98569063,
            "range": "± 1347644",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 112971508,
            "range": "± 1018991",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 326614343,
            "range": "± 35017421",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 120,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 133,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 111,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 109,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2252,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2081,
            "range": "± 106",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2466,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 814,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4196,
            "range": "± 73",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3426,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 878,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4514,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3833,
            "range": "± 138",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 927,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4686,
            "range": "± 125",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 4029,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1021,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4878,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4113,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1540,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7814,
            "range": "± 68",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7166,
            "range": "± 110",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1928,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 10963,
            "range": "± 211",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 11670,
            "range": "± 82",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "d1c5812bd0aa161cb8688ed516eb787bab989023",
          "message": "fix(orm): report a transaction the database ended instead of committing what follows (#1121)\n\n* fix(orm): pre-create the absolute file of a sqlite://// DSN\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): refuse statements after the database ended a managed transaction\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* feat(orm): add Orm::ensure_in_transaction for work that needs a transaction\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): apply the review of ended transactions and add strict transactions\n\n- a refused raw statement also stops the final commit\n- a deadlock is recognized by its error number, not by SQLSTATE 40xxx\n- a PostgreSQL transaction that SQLx rolled back fails for every\n  application; later ORM calls after an error are not sent\n- PostgreSQL's discarded commit and raw COMMIT/ROLLBACK keep their 13.0\n  result, with a warning, unless [app] behavior = \"13.1\",\n  OrmConfig::with_strict_transactions or Orm::set_strict_transactions\n- the scan reads nested, `#` and `/*! */` comments, BEGIN NOT ATOMIC and\n  every statement of a SQLite text\n- #[rullst_orm::test] has the same checks; a held handle no longer hangs\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* chore(core): drop a needless borrow in the pool configuration\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): let raw SQL repair a failed PostgreSQL transaction\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(orm): state when an ended transaction is an error\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm): expect PostgreSQL's own refusal of plain statements\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(orm): list transaction control outside Orm::raw as not detected\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* feat(orm): report a strict transaction that a macro statement ended\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ci): run the workspace test shards on bash 3.2\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* refactor(orm): decide the macro check's exemption in one function\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): let MySQL migrations ignore errors after their DDL as in 13.0\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(cli): format only the generated project\n\n`cargo fmt --all` also passed every file of the path dependencies, which\nexceeds the length of a Windows command line.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(orm): name the migration exception in the changelog\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm): cover the macro check's switch and the audit insert on PostgreSQL\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm): cover dropping a native enum outside a transaction\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm): refuse every generated write after a lost transaction\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-22T22:18:18-03:00",
          "tree_id": "e99f266e8dbff0d2be56a66c29204577e6f46624",
          "url": "https://github.com/Rullst/Rullst/commit/d1c5812bd0aa161cb8688ed516eb787bab989023"
        },
        "date": 1797989266143,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 993406,
            "range": "± 33200",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 26617,
            "range": "± 979",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2213,
            "range": "± 83",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2682,
            "range": "± 196",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 970,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 660859,
            "range": "± 7929",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 690879,
            "range": "± 5789",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1325855,
            "range": "± 7781",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 3878512,
            "range": "± 109834",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 6992948,
            "range": "± 215594",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 7483646,
            "range": "± 187933",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 13984510,
            "range": "± 100425",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 41522623,
            "range": "± 458895",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 16307459,
            "range": "± 174826",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 50449527,
            "range": "± 1446875",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 58184628,
            "range": "± 684586",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 171489856,
            "range": "± 1058333",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 94,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 79,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 33,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 84,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 67,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1395,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1205,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1441,
            "range": "± 158",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 466,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2454,
            "range": "± 145",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 1996,
            "range": "± 99",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 521,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2618,
            "range": "± 109",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2271,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 543,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2754,
            "range": "± 201",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2367,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 599,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 2909,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2494,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 896,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4301,
            "range": "± 134",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 3959,
            "range": "± 178",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1099,
            "range": "± 40",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 5984,
            "range": "± 189",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6483,
            "range": "± 74",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "2ebccb8458a879596a3465a476cb5c039ff902e5",
          "message": "docs: teach the 13.1 HTTP re-exports and describe the html! raw-text guards one way (#1106)\n\n* docs: teach the 13.1 HTTP re-exports and describe the html! raw-text guards one way\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* docs(frontend): use a plain nonce value in the html! example\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(ci): run the workspace test shards on bash 3.2\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(cli): format only the generated project\n\n`cargo fmt --all` also passed every file of the path dependencies, which\nexceeds the length of a Windows command line.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-22T22:45:43-03:00",
          "tree_id": "d55eebab5610aeb26a1ef45e93a29bb9c0b050c6",
          "url": "https://github.com/Rullst/Rullst/commit/2ebccb8458a879596a3465a476cb5c039ff902e5"
        },
        "date": 1797992107358,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1089224,
            "range": "± 3791",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 34795,
            "range": "± 100",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2583,
            "range": "± 262",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3202,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1085,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 821961,
            "range": "± 16087",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 865531,
            "range": "± 21222",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1748284,
            "range": "± 38565",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5114216,
            "range": "± 14958",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8734933,
            "range": "± 19866",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9040676,
            "range": "± 79715",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 18186927,
            "range": "± 25262",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 52554366,
            "range": "± 91691",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 20063959,
            "range": "± 51347",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 61830336,
            "range": "± 156979",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 72745224,
            "range": "± 882060",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 206537520,
            "range": "± 1390141",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 98,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 97,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 38,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 92,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 68,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1465,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1336,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1586,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 496,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2759,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2273,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 558,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2980,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2542,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 599,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3136,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2700,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 667,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3308,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2780,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1033,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5429,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5082,
            "range": "± 40",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1233,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7440,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8072,
            "range": "± 37",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "42d0a6f8088e04fcb05b938dc53c69edea82a5a7",
          "message": "test(studio): check the MySQL time limit with a statement that works, not SLEEP() (#1131)\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-22T23:35:04-03:00",
          "tree_id": "867c65fd629929731400772c89dc76560b69933a",
          "url": "https://github.com/Rullst/Rullst/commit/42d0a6f8088e04fcb05b938dc53c69edea82a5a7"
        },
        "date": 1797994781271,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 934074,
            "range": "± 31052",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 24504,
            "range": "± 899",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2145,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2485,
            "range": "± 48",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 915,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 621073,
            "range": "± 8229",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 652419,
            "range": "± 9544",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1258966,
            "range": "± 9673",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 3641331,
            "range": "± 39730",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 6526078,
            "range": "± 92718",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 6933740,
            "range": "± 209476",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 13596237,
            "range": "± 193515",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 41107529,
            "range": "± 400613",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 16589802,
            "range": "± 172444",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 50074831,
            "range": "± 884400",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 58241807,
            "range": "± 1751392",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 161085979,
            "range": "± 3603078",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 88,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 75,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 31,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 78,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 62,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1296,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1127,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1371,
            "range": "± 76",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 438,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2368,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 1887,
            "range": "± 52",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 513,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2428,
            "range": "± 77",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2047,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 504,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2541,
            "range": "± 91",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2182,
            "range": "± 59",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 583,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 2683,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2256,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 825,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4085,
            "range": "± 89",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 3787,
            "range": "± 108",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1024,
            "range": "± 61",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 5547,
            "range": "± 90",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6105,
            "range": "± 246",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "d06ede735369256b0b2a0d169453ab78f5369d35",
          "message": "feat(capital): add begin to the SQL quota and webhook replay stores (#1133)\n\nSqlQuotaStore::begin and SqlWebhookReplayStore::begin open the transaction\ntheir *_with_transaction methods take through the ORM's begin helper, so a\ncaller dropped during BEGIN on MySQL or MariaDB does not return the\nconnection inside a transaction. The guides use them instead of\npool().begin(), and the LMS example uses Orm::begin_transaction.\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T00:00:14-03:00",
          "tree_id": "133d6a2383f093527f15e22710cf07de31916059",
          "url": "https://github.com/Rullst/Rullst/commit/d06ede735369256b0b2a0d169453ab78f5369d35"
        },
        "date": 1797995624959,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145255,
            "range": "± 1452",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30365,
            "range": "± 222",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3060,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3701,
            "range": "± 188",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1393,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 854514,
            "range": "± 6132",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 895185,
            "range": "± 6495",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2030856,
            "range": "± 12927",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5939832,
            "range": "± 100272",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9433961,
            "range": "± 177243",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9803318,
            "range": "± 205768",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 21435526,
            "range": "± 54515",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 62861487,
            "range": "± 108942",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 24042840,
            "range": "± 18181",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 73392246,
            "range": "± 103827",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 84279374,
            "range": "± 2989820",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 241695100,
            "range": "± 1018129",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 102,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 100,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 36,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 95,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 76,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1819,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1646,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1994,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 601,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3391,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2739,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 682,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3590,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3094,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 703,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3730,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3207,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 813,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3843,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3274,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1212,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6159,
            "range": "± 61",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5512,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1491,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8274,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9209,
            "range": "± 51",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "0654882301690ee84cda9fb517179d4dc2ee82fb",
          "message": "docs: record the Discord sign-in run with a real account (#1130)\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T00:27:03-03:00",
          "tree_id": "b91f0762e286ce794cffe27e59d4cd3c791ccd5c",
          "url": "https://github.com/Rullst/Rullst/commit/0654882301690ee84cda9fb517179d4dc2ee82fb"
        },
        "date": 1797997169264,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306136,
            "range": "± 2324",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 36832,
            "range": "± 341",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3831,
            "range": "± 151",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4656,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1656,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1144523,
            "range": "± 9371",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1205665,
            "range": "± 9682",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2689902,
            "range": "± 31005",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7818050,
            "range": "± 25714",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12387608,
            "range": "± 210647",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 12771295,
            "range": "± 179419",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 28320601,
            "range": "± 192286",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 82922998,
            "range": "± 450386",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 32619941,
            "range": "± 128331",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 98739088,
            "range": "± 161091",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 113532643,
            "range": "± 1058658",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 326507872,
            "range": "± 1871912",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 122,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 128,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 110,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 106,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2241,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2043,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2457,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 803,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4329,
            "range": "± 53",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3424,
            "range": "± 68",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 874,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4545,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3821,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 918,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4723,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 4056,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1010,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4940,
            "range": "± 102",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4192,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1534,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7781,
            "range": "± 297",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7148,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1952,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 10953,
            "range": "± 183",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 11935,
            "range": "± 275",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "bebd30ca1dce374e4d7915a011df92a82314412c",
          "message": "fix: known defects in memoize, compile errors, the CLI and start-up output (#1129)\n\n* fix(cli): stop every process of a rustfmt that times out\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): report [server] limits out of range in deploy:doctor\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): link every migration checklist up to the upgrade target\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): name what generate:ai-context --check found stale\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): say how to continue when a generated file exists\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): print the environment Server resolved and its source\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(mail): warn when a deployment sends SMTP to the assumed host\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): name the valid options when an attribute option is unknown\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): point comment and catalog errors at their cause\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): explain html! values and routes! methods that do not compile\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(rullst): ignore leftovers of the Rullst.toml test mocks\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(facade): move Core's compile-error cases to the facade\n\nTheir output no longer depends on the features, and Core's mutants do not run them.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): start a server whose standard output is closed\n\nThe start-up lines use console::stdout_line instead of println!.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): stop rustfmt when its generator is interrupted\n\nA watchdog shell ends the group on Unix; on Windows rustfmt stays in the console group. Without /proc the exit is observed with waitid or try_wait.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(mail): only warn when the environment of an SMTP worker is invalid\n\nWithout MAIL_HOST such a worker sent mail before the warning existed.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): keep the parts of a function that #[memoize] dropped\n\nAttributes, unsafe, where clauses, generics, destructured parameters and async are kept, and the key identifies the instance. A method that uses self is refused; unused parts are left out with a warning.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): name the feature a missing derived method needs\n\nTraits that only the compiler's search finds carry the feature's name.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(cli): drop a needless borrow in the rustfmt test\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm-macros): cover the option hint for a three-letter word\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: run the missing-feature test of the ORM\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): start the rustfmt watchdog before rustfmt\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* refactor(macros): parse HTML comments as a syn type\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): read format strings, keep floats exact and cut the cost of a memoized hit\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm): use option names in the hint tests that no spell checker corrects\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): tell the word use in html! from an import\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(core): pin when a memoized entry expires and drop the f32 check\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(macros): describe the calls that memoize refuses since 13.1 and equal map keys\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(cli): classify the memoize row of the migration guide and test its item scan\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): let no word of html! text hide what follows from memoize\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): report a sensitive field without panicking on a closed stderr\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(mail): log a message without panicking on a closed stdout\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm): drop conversions that the date types no longer need\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): skip nested items and async arguments inside the macros of a memoized function\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs: say which memoized functions stop compiling and that log lines are not captured\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): take async in html! text for code only before a block or closure\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ci): expand an empty argument list on macOS's bash 3.2\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): resolve the project path before naming stale AI context\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T01:18:43-03:00",
          "tree_id": "a38aa06d012ba2b244f82e4e1fe302f6c0bf273a",
          "url": "https://github.com/Rullst/Rullst/commit/bebd30ca1dce374e4d7915a011df92a82314412c"
        },
        "date": 1798000181006,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1088366,
            "range": "± 1797",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35845,
            "range": "± 105",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2639,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3334,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1079,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 791356,
            "range": "± 28825",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 838385,
            "range": "± 22624",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1789823,
            "range": "± 37259",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5220545,
            "range": "± 70991",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8578901,
            "range": "± 20445",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 8966169,
            "range": "± 49560",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 18715616,
            "range": "± 62284",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 53839588,
            "range": "± 147646",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 20528985,
            "range": "± 88232",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 62757638,
            "range": "± 129340",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 74235751,
            "range": "± 632438",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 210847826,
            "range": "± 1795296",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 99,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 94,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 37,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 91,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 68,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1459,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1324,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1588,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 498,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2774,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2245,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 558,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2944,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2537,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 572,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3077,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2662,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 674,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3227,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2781,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1098,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5412,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5064,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1309,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7370,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8072,
            "range": "± 60",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "3f210251e7ab86a3239dc74701a266e1839c0553",
          "message": "fix: keep library output from panicking on a closed stream (#1136)\n\n* fix(cli): stop every process of a rustfmt that times out\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): report [server] limits out of range in deploy:doctor\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): link every migration checklist up to the upgrade target\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): name what generate:ai-context --check found stale\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): say how to continue when a generated file exists\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): print the environment Server resolved and its source\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(mail): warn when a deployment sends SMTP to the assumed host\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): name the valid options when an attribute option is unknown\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): point comment and catalog errors at their cause\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): explain html! values and routes! methods that do not compile\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(rullst): ignore leftovers of the Rullst.toml test mocks\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(facade): move Core's compile-error cases to the facade\n\nTheir output no longer depends on the features, and Core's mutants do not run them.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): start a server whose standard output is closed\n\nThe start-up lines use console::stdout_line instead of println!.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): stop rustfmt when its generator is interrupted\n\nA watchdog shell ends the group on Unix; on Windows rustfmt stays in the console group. Without /proc the exit is observed with waitid or try_wait.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(mail): only warn when the environment of an SMTP worker is invalid\n\nWithout MAIL_HOST such a worker sent mail before the warning existed.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): keep the parts of a function that #[memoize] dropped\n\nAttributes, unsafe, where clauses, generics, destructured parameters and async are kept, and the key identifies the instance. A method that uses self is refused; unused parts are left out with a warning.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): name the feature a missing derived method needs\n\nTraits that only the compiler's search finds carry the feature's name.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(cli): drop a needless borrow in the rustfmt test\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm-macros): cover the option hint for a three-letter word\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: run the missing-feature test of the ORM\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): start the rustfmt watchdog before rustfmt\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* refactor(macros): parse HTML comments as a syn type\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): read format strings, keep floats exact and cut the cost of a memoized hit\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm): use option names in the hint tests that no spell checker corrects\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): tell the word use in html! from an import\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(core): pin when a memoized entry expires and drop the f32 check\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(macros): describe the calls that memoize refuses since 13.1 and equal map keys\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(cli): classify the memoize row of the migration guide and test its item scan\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): let no word of html! text hide what follows from memoize\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): report a sensitive field without panicking on a closed stderr\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(mail): log a message without panicking on a closed stdout\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm): drop conversions that the date types no longer need\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): skip nested items and async arguments inside the macros of a memoized function\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs: say which memoized functions stop compiling and that log lines are not captured\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): take async in html! text for code only before a block or closure\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ci): expand an empty argument list on macOS's bash 3.2\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core,orm,auth,security): keep library lines from panicking on a closed stream\n\nStdoutAuditLogger returns an error for a lost audit line instead.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): accept two more kinds of memoized function that 13.0 compiled\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): resolve the project path before naming stale AI context\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm,macros): check the query debug line in every build and drop an index\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(capital): open the SQLite fixture by its Windows path\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T03:41:07-03:00",
          "tree_id": "cc4da0f243c2f47fa445fb203e6b660e95edf1f0",
          "url": "https://github.com/Rullst/Rullst/commit/3f210251e7ab86a3239dc74701a266e1839c0553"
        },
        "date": 1798008814638,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1144998,
            "range": "± 2466",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30277,
            "range": "± 1212",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3068,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3724,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1366,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 835534,
            "range": "± 6520",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 875732,
            "range": "± 9358",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2084893,
            "range": "± 11168",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6074088,
            "range": "± 41133",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8702478,
            "range": "± 47959",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9129975,
            "range": "± 23694",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 21998800,
            "range": "± 90100",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 64284903,
            "range": "± 288945",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 24574089,
            "range": "± 98761",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 74456554,
            "range": "± 133016",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 86280421,
            "range": "± 867930",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 249100087,
            "range": "± 2179972",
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
            "value": 100,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 36,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 93,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1814,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1673,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2049,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 602,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3293,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2733,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 688,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3533,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3050,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 706,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3741,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3219,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 791,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3775,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3288,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1202,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5971,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5560,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1497,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8023,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8836,
            "range": "± 20",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "72900bc69d74f94c7646dcad85693a3254f36130",
          "message": "docs(orm): give the form of a Windows path in a SQLite URL (#1137)\n\nTwo tests used the form that fails on Windows. Fixes two rustdoc links.\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T04:29:28-03:00",
          "tree_id": "63c14a7702480d573ee60e9011cc333fce1c402e",
          "url": "https://github.com/Rullst/Rullst/commit/72900bc69d74f94c7646dcad85693a3254f36130"
        },
        "date": 1798012020268,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1089775,
            "range": "± 3411",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 37529,
            "range": "± 293",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2635,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3314,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1103,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 813447,
            "range": "± 7915",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 830837,
            "range": "± 37779",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1880920,
            "range": "± 56533",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5118631,
            "range": "± 72102",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8474931,
            "range": "± 76008",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 8947883,
            "range": "± 49595",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 19017161,
            "range": "± 112535",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 54308970,
            "range": "± 102578",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 20831171,
            "range": "± 82591",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 62761453,
            "range": "± 153539",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 74595542,
            "range": "± 792553",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 213800882,
            "range": "± 1745628",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 103,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 96,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 38,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 92,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 69,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1440,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1310,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1589,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 484,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2827,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2285,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 546,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3013,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2519,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 558,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3139,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2674,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 665,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3313,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2785,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 961,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5320,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4975,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1177,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7458,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 7942,
            "range": "± 34",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "cce14bc2fc239280c2a3b604a6b3aecf309ff79d",
          "message": "chore(deps): require ammonia 4.2.7 (RUSTSEC-2026-0716) (#1140)\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T05:02:56-03:00",
          "tree_id": "5b841974718f7d8054e5a8a6d85cd7e6fdc16f7e",
          "url": "https://github.com/Rullst/Rullst/commit/cce14bc2fc239280c2a3b604a6b3aecf309ff79d"
        },
        "date": 1798013887235,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1092641,
            "range": "± 2801",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 37809,
            "range": "± 265",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2631,
            "range": "± 61",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3321,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1082,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 818177,
            "range": "± 31154",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 862936,
            "range": "± 33386",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1812781,
            "range": "± 33016",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5129912,
            "range": "± 45904",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8619068,
            "range": "± 51750",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9064029,
            "range": "± 24943",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 18853065,
            "range": "± 60835",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 54121876,
            "range": "± 227729",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 20622462,
            "range": "± 157304",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 62831323,
            "range": "± 131202",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 74379985,
            "range": "± 872728",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 211467578,
            "range": "± 1566588",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 100,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 97,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 38,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 92,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 69,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1468,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1330,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1602,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 482,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2845,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2260,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 561,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2996,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2539,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 558,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3147,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2666,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 657,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3268,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2802,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 964,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5280,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4972,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1180,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7286,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8064,
            "range": "± 28",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "40429cff5cdaa8ed8ee4c9d456c3aa1f47e1c9be",
          "message": "fix(nexus): keep stored values that a masked edit form sends back (#1138)\n\n* fix(nexus): keep stored values that a masked edit form sends back\n\nWith enable_pii_masking the edit form shows asterisks for e-mail addresses\nand long numbers, and an update could store them. pii_masking_middleware\nnow adds a PiiMasking request extension whose review() recognizes such\nvalues. Nexus drops a value sent back as shown, refuses edited values and\nrecord keys that still hold masked text, and shows a masked number in a\ntext input.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(nexus): run the masked form scenarios on every database\n\nThe scenarios move to the shared SQL matrix, so PostgreSQL, MySQL and\nMariaDB run them as well as SQLite, and mutation testing, which builds the\nPostgreSQL pool, measures the masked form code.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(nexus): refuse partly edited, new and ambiguous masked values\n\n- PiiMasking::review counts masked fragments instead of comparing sets, so a\n  stored literal no longer admits a masked address or number.\n- Single-line fields refuse any asterisk that the masked stored value lacks.\n- Creating a record refuses masked text, keys included.\n- A masked enum option is kept only when it names the stored one alone.\n- Test a batch selection that mixes a normal and a masked key.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(nexus): refuse the rest of a mask beside a stored asterisk\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T05:49:44-03:00",
          "tree_id": "365ad191c264066f9210b3e5b7a4d72edf21c54f",
          "url": "https://github.com/Rullst/Rullst/commit/40429cff5cdaa8ed8ee4c9d456c3aa1f47e1c9be"
        },
        "date": 1798016319174,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145304,
            "range": "± 1252",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30455,
            "range": "± 304",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3186,
            "range": "± 68",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3958,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1361,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 920813,
            "range": "± 6645",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 945459,
            "range": "± 5695",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2156638,
            "range": "± 14161",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6298446,
            "range": "± 24298",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9886960,
            "range": "± 71321",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10263082,
            "range": "± 87373",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 22771337,
            "range": "± 118014",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 66441743,
            "range": "± 776321",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25523126,
            "range": "± 36858",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 75382359,
            "range": "± 422958",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 90403428,
            "range": "± 1586440",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 261058675,
            "range": "± 908118",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 103,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 100,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 36,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 90,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1836,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1708,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2104,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 624,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3362,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2760,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 731,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3633,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3106,
            "range": "± 66",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 741,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3790,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3313,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 834,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3921,
            "range": "± 166",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3365,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1223,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6121,
            "range": "± 88",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5659,
            "range": "± 75",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1537,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8452,
            "range": "± 80",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9238,
            "range": "± 90",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "399fed741af05a8e5468f6d7172761b030cc10ad",
          "message": "fix(cli): read billing and reset settings before the server starts (#1139)\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T06:04:46-03:00",
          "tree_id": "de68949627aaca370f17ca253711b8a07ff79724",
          "url": "https://github.com/Rullst/Rullst/commit/399fed741af05a8e5468f6d7172761b030cc10ad"
        },
        "date": 1798017354915,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1409852,
            "range": "± 6729",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 45905,
            "range": "± 488",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3427,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4253,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1488,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1156858,
            "range": "± 5791",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1190127,
            "range": "± 5306",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2532269,
            "range": "± 5653",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7225130,
            "range": "± 21823",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12159987,
            "range": "± 34741",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 12528495,
            "range": "± 54031",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 26226722,
            "range": "± 238761",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 75665637,
            "range": "± 305483",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 30349424,
            "range": "± 205370",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 87933277,
            "range": "± 875789",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 104429522,
            "range": "± 569423",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 299482083,
            "range": "± 3787895",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 127,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 119,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 51,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 124,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 92,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2003,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1809,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2181,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 652,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3694,
            "range": "± 58",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2956,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 737,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4091,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3425,
            "range": "± 67",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 766,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4207,
            "range": "± 59",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3588,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 865,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4398,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3697,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1289,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6894,
            "range": "± 60",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6337,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1575,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 9458,
            "range": "± 206",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 10301,
            "range": "± 45",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "ae2ea217bea4ce31f6fd6700fbca2023ee22f9ba",
          "message": "fix(privacy): keep the discriminants of AgeError as in 13.0 (#1141)\n\n* fix(privacy): keep the discriminants of AgeError as in 13.0\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* chore(privacy): update the public API listing for the variant order\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T06:48:52-03:00",
          "tree_id": "978e40e4727c268862292994e8fbdbdaffe650d8",
          "url": "https://github.com/Rullst/Rullst/commit/ae2ea217bea4ce31f6fd6700fbca2023ee22f9ba"
        },
        "date": 1798019880083,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1007494,
            "range": "± 2833",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30210,
            "range": "± 118",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2470,
            "range": "± 188",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3076,
            "range": "± 263",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1013,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 791969,
            "range": "± 4498",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 827258,
            "range": "± 27265",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1692686,
            "range": "± 9837",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5552657,
            "range": "± 352455",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8368433,
            "range": "± 17186",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 8660834,
            "range": "± 348774",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 17517026,
            "range": "± 23500",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 50502591,
            "range": "± 165132",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 21569854,
            "range": "± 1645777",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 56909764,
            "range": "± 2115236",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 71226123,
            "range": "± 553943",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 212778442,
            "range": "± 14614047",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 91,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 90,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 36,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 85,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 70,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1366,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1248,
            "range": "± 99",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1497,
            "range": "± 86",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 456,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2572,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2071,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 520,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2758,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2367,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 535,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2905,
            "range": "± 193",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2477,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 632,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3045,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2590,
            "range": "± 169",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 913,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4986,
            "range": "± 95",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4646,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1121,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6874,
            "range": "± 139",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 7494,
            "range": "± 39",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "62048b52bf842083beeb9b0da942c94e5d7fc828",
          "message": "fix(ai): judge set-aside text and HTML attributes in the guardrail's image check (#1142)\n\n* fix(ai): refuse a text over 64 KiB that holds an image without reading it\n\nThe image readers take time in proportion to the text, over 1 s per MiB\nfor text written to be slow, on the caller's task. A text longer than\n64 KiB whose readings hold `![` or an image start tag is now refused as\ndata_exfiltration unread; any other text is judged as before.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(ai): apply renderers' definition steps as written in the image check\n\nRead the text with link reference definitions removed as several\nrenderers' own expressions remove them: a definition kept unless its\nlabel is used, a title after blank lines given back as text, removal\nrepeated until none is left, and definitions inside list items. Remove\nthe blank lines between the items of a quoted list, count U+2424 as\nwhite space before a target, and refuse text whose readings exceed\ntheir bounds. Test models gain the repeated removal, loose lists and a\nsecond renderer's definition and image steps.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(ai): read definition destinations in linear time and check RAG context after cutting\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(ai): cover the definition readings' removal modes and pre-checks\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(ai): drop equivalent branches from the definition readings\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(ai): keep earlier readings, read definition steps in written case, read every choice of kept definitions\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* fix(ai): keep earlier readings beside the definition steps and bound their cost\n\nRead the first renderer's step in the written case, every choice of kept\ndefinitions holding a `!` (at most three), list definitions at any\nindentation and lists holding a nested list; refuse readings over 256 KiB.\nLet the size bound find images a returned title makes; add regex to the\nfuzz lock file.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* test(ai): pin the bound on the bytes the image check judges\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(ai): read a quote line without a definition; lock regex for the Nexus fuzzer\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): read definitions and tags a renderer makes by setting text aside or decoding\n\nRead the first renderer's definition step also with code elements and\nblocks set aside, and the HTML tags with decimal references and backslash\nescapes decoded. State what reaches the judged-size bound.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): refuse loading attributes a renderer writes from Markdown\n\nAdd an attribute reader for text that renderers copy unescaped into an\nHTML attribute or read as an attribute list, with values left open, and\nan embedded frame. Treat an item after an item without text as a nested\nlist.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(ai): cover the missed mutants of the image check's tag and span readers\n\nDrop index arithmetic and checks that could not change a verdict, and test\nthe ones that can.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): carry label state to the blank line in the attribute reader\n\nA label can end at a later `]` on another line, and a carriage return ends\na line. Leave template expressions and `oneof` alone, cover the mutants the\ngate missed and drop code no test could tell apart.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): judge loading attributes by where they stand, not by renderer\n\n- refuse one near a label with a target, in braces, or on a line that\n  opens a code block, table or directive, library names included\n- refuse image directives with a source that is not local\n- end a `#[` tag at its first `]`, so attributes in Rust code pass\n- sweep text once when image tags overlap\n- state the measured cost and the text this refuses\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): read attribute lists and image tags as their renderers write them\n\n- drop quotes and marks inside names and values of a list in braces\n- let words after a list's leading `:` pass, code is refused\n- refuse an `image` tag that holds a link or an address\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): keep reading a list value past a brace a quote may cover\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): leave plain code out of the attribute reading and close its gaps\n\nJudges no attribute in a plain fence or a simple code span, reads what a\nrenderer decodes as text only, ends lists, frames and list marks where\ntheir readers do, keeps the rule for image tags after an unclosed tag, and\nreads each byte a bounded number of times.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(ai): state what the attribute check leaves out and its measured cost\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): read attribute lists that run over lines after a target or address\n\nKeeps what an address needs from byte to byte instead of reading back at\neach mark, and pairs no code span over a line that could start a block.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): read library names in brackets and labels that start in code\n\nAlso states the measured cost of the attribute check.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(ai): pin the paragraph and list ends of the attribute reading\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): judge code as text wherever its backticks are in doubt\n\nA backtick in a target, tag or address, over a line end, a pipe or the\nstart of a target, and a fence in an HTML block no longer hide text from\nthe attribute reading. A fence right after a line of text is code. An\narrow after a quote in a label or target can leave a value open.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): judge fences after formulas, HTML blocks and empty fences as text\n\nA fence mark in a formula, one right after its opening mark, one followed\nby a form feed, and a code span with a `>` after an HTML block started no\nlonger count as places where plain code starts or ends. A quote before a\n`{` in a link target now counts for a `=>` as well.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): read library attribute names that hold other characters\n\nA name such as an event with a modifier outside ASCII letters, digits and\nthe usual marks is now judged like the others a script library reads.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): keep links whose path holds a library name before a query\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(ai): use one spelling in a code answer\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T08:34:54-03:00",
          "tree_id": "744964ce71350159656af4628341c4b2bda82897",
          "url": "https://github.com/Rullst/Rullst/commit/62048b52bf842083beeb9b0da942c94e5d7fc828"
        },
        "date": 1798026293035,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1084388,
            "range": "± 1185",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 37897,
            "range": "± 170",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2624,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3238,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1095,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 838129,
            "range": "± 8472",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 906513,
            "range": "± 29377",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1795199,
            "range": "± 4033",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5252454,
            "range": "± 13449",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9069439,
            "range": "± 28300",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9383948,
            "range": "± 13924",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 18909043,
            "range": "± 66061",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 54485594,
            "range": "± 91479",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 20952104,
            "range": "± 56853",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 60900622,
            "range": "± 489160",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 76476231,
            "range": "± 488933",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 218336299,
            "range": "± 1017978",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 103,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 97,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 38,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 91,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 68,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1469,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1315,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1577,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 486,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2753,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2237,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 547,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2999,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2525,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 562,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3095,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2677,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 648,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3283,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2761,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1000,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5488,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5038,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1248,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7466,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8118,
            "range": "± 35",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "d93a056466adc65b12e82ff56fa4c7a2169e9afb",
          "message": "test(security): keep the firewall test's store without leaking it (#1143)\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T08:54:44-03:00",
          "tree_id": "54e087ff9738d587fa24fac9b361caf1ec5020ce",
          "url": "https://github.com/Rullst/Rullst/commit/d93a056466adc65b12e82ff56fa4c7a2169e9afb"
        },
        "date": 1798027434559,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 995231,
            "range": "± 44801",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 26494,
            "range": "± 348",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2260,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2745,
            "range": "± 63",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 943,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 701887,
            "range": "± 7750",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 734903,
            "range": "± 21712",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1432836,
            "range": "± 57775",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 4038503,
            "range": "± 31747",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7377334,
            "range": "± 257293",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 7613918,
            "range": "± 206223",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 14834771,
            "range": "± 182579",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 43380755,
            "range": "± 274581",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 17128691,
            "range": "± 423719",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 51250738,
            "range": "± 2254641",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 63714249,
            "range": "± 574461",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 183257915,
            "range": "± 2010619",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 95,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 78,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 34,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 82,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 65,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1372,
            "range": "± 89",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1177,
            "range": "± 64",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1434,
            "range": "± 90",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 470,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2410,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 1953,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 509,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2645,
            "range": "± 139",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2205,
            "range": "± 74",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 526,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2707,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2351,
            "range": "± 150",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 579,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 2806,
            "range": "± 54",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2381,
            "range": "± 140",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 860,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4462,
            "range": "± 200",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4074,
            "range": "± 83",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1101,
            "range": "± 81",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6307,
            "range": "± 297",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6695,
            "range": "± 464",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "e77932254af7ba5b9a35d982d3cefd4a03740545",
          "message": "test(ai): scale the time limits of linear-time tests under sanitizers (#1144)\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T09:53:57-03:00",
          "tree_id": "6d0b60e16e23b8500c6161a7e803d2f9304414b6",
          "url": "https://github.com/Rullst/Rullst/commit/e77932254af7ba5b9a35d982d3cefd4a03740545"
        },
        "date": 1798031321545,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145272,
            "range": "± 16802",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30290,
            "range": "± 220",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3251,
            "range": "± 132",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4000,
            "range": "± 46",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1398,
            "range": "± 58",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 925202,
            "range": "± 11441",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 948974,
            "range": "± 8118",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2164678,
            "range": "± 7116",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6322313,
            "range": "± 43619",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 11267830,
            "range": "± 226365",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 11306335,
            "range": "± 157810",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23257348,
            "range": "± 379968",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 67865655,
            "range": "± 1134836",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25609139,
            "range": "± 47057",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 75636860,
            "range": "± 73287",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 90087025,
            "range": "± 432887",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 261762688,
            "range": "± 1471139",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 103,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 100,
            "range": "± 0",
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
            "value": 92,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1827,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1655,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2060,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 599,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3364,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2815,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 692,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3725,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3214,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 718,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3844,
            "range": "± 64",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3334,
            "range": "± 59",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 839,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3950,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3414,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1225,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6251,
            "range": "± 103",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5761,
            "range": "± 68",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1551,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8547,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9289,
            "range": "± 103",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "6d631b3f2589ae5be76e080acf4a07e6481bbeb0",
          "message": "ci: run the deployment check beside the runner's own proxy (#1147)\n\n* ci: name and outwait a host port that is briefly taken in the deployment check\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: publish the deployment check's Caddy beside the runner's own proxy\n\nThe first diagnosis named it: outbound-proxy listens on 127.0.0.2:443 of\nsome hosted runners and stays, so waiting for the port could not help.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T11:33:04-03:00",
          "tree_id": "e17dc04d0678bb77fabbda8cd62afd107c7b17e1",
          "url": "https://github.com/Rullst/Rullst/commit/6d631b3f2589ae5be76e080acf4a07e6481bbeb0"
        },
        "date": 1798037334455,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1000035,
            "range": "± 9515",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 26374,
            "range": "± 283",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2239,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2723,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 977,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 678312,
            "range": "± 10362",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 714901,
            "range": "± 8426",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1416349,
            "range": "± 22230",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 3989515,
            "range": "± 72006",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7135777,
            "range": "± 94359",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 7502744,
            "range": "± 120279",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 14621355,
            "range": "± 129300",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 42821608,
            "range": "± 532610",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 17021043,
            "range": "± 97733",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 50340665,
            "range": "± 854922",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 63466120,
            "range": "± 753061",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 181879046,
            "range": "± 1485343",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 94,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 80,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 33,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 84,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 68,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1380,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1181,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1474,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 471,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2510,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 1984,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 517,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2703,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2221,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 532,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2748,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2287,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 596,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 2860,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2421,
            "range": "± 76",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 912,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4521,
            "range": "± 48",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4133,
            "range": "± 48",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1133,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6209,
            "range": "± 184",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6691,
            "range": "± 87",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "f9bd6f36e07aeb7acd5807284a31e1b483e2a6d2",
          "message": "test(ai): measure the growth of a check again when a busy machine slows it (#1148)\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T11:52:58-03:00",
          "tree_id": "879e5a3116e363f60edefab4a590472a9dc95885",
          "url": "https://github.com/Rullst/Rullst/commit/f9bd6f36e07aeb7acd5807284a31e1b483e2a6d2"
        },
        "date": 1798038246837,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145183,
            "range": "± 7998",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30261,
            "range": "± 215",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3217,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3949,
            "range": "± 58",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1360,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 922264,
            "range": "± 15494",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 957140,
            "range": "± 6362",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2150123,
            "range": "± 5732",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6297437,
            "range": "± 44325",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9713564,
            "range": "± 129406",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10062168,
            "range": "± 21133",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 22704531,
            "range": "± 30580",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 66391930,
            "range": "± 100735",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25451779,
            "range": "± 157084",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 76965831,
            "range": "± 878168",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 90599423,
            "range": "± 881570",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 259931997,
            "range": "± 664093",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 103,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 100,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 36,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 93,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1807,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1652,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2014,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 621,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3351,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2784,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 707,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3631,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3130,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 729,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3852,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3304,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 828,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3925,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3378,
            "range": "± 177",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1234,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6211,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5700,
            "range": "± 97",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1528,
            "range": "± 54",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8512,
            "range": "± 90",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9308,
            "range": "± 214",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "cfab077dacec627f45596e98eab4864e1560663e",
          "message": "fix(core): restore the database behind a symbolic link (#1146)\n\n* fix(core): restore the database behind a symbolic link\n\nThe rename replaced the link and left the real database as it was. The\nsafety copy now gets its final name only once it is complete.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* refactor(core): copy the raw safety files in one blocking function\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): drop a safety copy whose directory could not be synced\n\nAlso tests that an unfinished copy never has the final name, and runs the\nlink tests on Windows.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T13:44:55-03:00",
          "tree_id": "0d12f1fcb7119f24913879c22c971763eb3e6afc",
          "url": "https://github.com/Rullst/Rullst/commit/cfab077dacec627f45596e98eab4864e1560663e"
        },
        "date": 1798045926474,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1307101,
            "range": "± 2741",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 36032,
            "range": "± 351",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3987,
            "range": "± 113",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4913,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1622,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 1214059,
            "range": "± 7282",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1252945,
            "range": "± 11406",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2723948,
            "range": "± 9401",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7988127,
            "range": "± 149984",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 12747972,
            "range": "± 57294",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 13146611,
            "range": "± 125304",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 28662892,
            "range": "± 192762",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 84496342,
            "range": "± 366833",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 31983328,
            "range": "± 106309",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 94764835,
            "range": "± 343398",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 114757462,
            "range": "± 866055",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 331312018,
            "range": "± 1739728",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 118,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 132,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 44,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 111,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 105,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2186,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1974,
            "range": "± 142",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2439,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 743,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4095,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3307,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 844,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4537,
            "range": "± 97",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3868,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 875,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4731,
            "range": "± 65",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3995,
            "range": "± 88",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 986,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4790,
            "range": "± 61",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4037,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1495,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7873,
            "range": "± 113",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 7182,
            "range": "± 102",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1910,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 10921,
            "range": "± 319",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 11992,
            "range": "± 177",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "57db3593526fae49629ca7d50e69e4ce2f745fdf",
          "message": "test(ai): correct the Markdown.pl list model of the guardrail's property test (#1152)\n\n* test(ai): end a Markdown.pl list at a line that starts with U+00A0\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(ai): keep the paragraphs of a loose Markdown.pl list item apart\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T15:02:06-03:00",
          "tree_id": "2f7ecf425631dde2cf19a3e4078753c74516c709",
          "url": "https://github.com/Rullst/Rullst/commit/57db3593526fae49629ca7d50e69e4ce2f745fdf"
        },
        "date": 1798050496915,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145555,
            "range": "± 13123",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30440,
            "range": "± 133",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3195,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3945,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1362,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 912940,
            "range": "± 6851",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 948398,
            "range": "± 5562",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2150321,
            "range": "± 4649",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6295648,
            "range": "± 10933",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 10133829,
            "range": "± 101078",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10282300,
            "range": "± 91708",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 22811563,
            "range": "± 759820",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 66448368,
            "range": "± 127306",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25506398,
            "range": "± 21934",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 75600226,
            "range": "± 94246",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 90560122,
            "range": "± 844415",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 260726300,
            "range": "± 1312417",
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
            "value": 100,
            "range": "± 0",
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
            "value": 94,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 74,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1808,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1642,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2021,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 596,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3344,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2753,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 683,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3627,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3078,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 706,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3800,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3244,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 802,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3890,
            "range": "± 98",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3323,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1226,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6258,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5724,
            "range": "± 197",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1538,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8616,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9317,
            "range": "± 25",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "b2281ad05c23117664e7cc8998c18c3c4c2bc62f",
          "message": "fix(security): exact MFA attempt limit, connect errors without body values, stricter ID tokens (#1151)\n\n* fix(cli): issue one reset token per cooldown under parallel requests\n\nThe generated `issue` read the last request and then replaced its row; on\nMySQL and MariaDB parallel requests all passed the read. A conditional DELETE\nand the primary key now decide.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): make the make:mfa attempt limit exact under parallel requests\n\nA new sign-in changes the live challenge with one conditional UPDATE that\nwrites neither attempts nor expiry. The disable form and the new\n`verify_step_up` count in the same row, and a challenge ends with the\naccount's session epoch. The relational CLI check runs the generated handlers\nunder parallel requests.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(connect): check nbf and require a single issuer in ID tokens\n\nnbf is optional and gets the 60-second leeway of exp and iat.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(connect): keep response body values out of errors\n\nA body in no recognized error format is described by its field names or its\nkind and size; a decoding error names the field or the expected type.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(security): say how a cached single-page app gets the CSRF cookie\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(connect): do not quote an unknown ID token algorithm\n\nThe error for an ID token header that cannot be read has a fixed text. An\nOAuth error without a description says so, and tests cover a null nbf.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): bind the second sign-in step to the checked account row\n\nThe generated sign-ins call second_step_at with the session epoch of the row\nwhose password or provider identity was checked. A statement that the database\nundid to end a deadlock or serialization conflict runs once more.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* feat(cli): report earlier MFA and reset limits in cargo rullst upgrade\n\nAdds V13-MFA-ATTEMPT-LIMIT and V13-PASSWORD-RESET-COOLDOWN and updates the\nmanual steps of the migration guide to the final generated code.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(migration): complete the by-hand steps of the MFA attempt limit\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(connect): build the JSON error constructor only where it is used\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T16:16:52-03:00",
          "tree_id": "372df0505a563c8ebce593624a88c520251fc82f",
          "url": "https://github.com/Rullst/Rullst/commit/b2281ad05c23117664e7cc8998c18c3c4c2bc62f"
        },
        "date": 1798054037561,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1090351,
            "range": "± 2643",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 41581,
            "range": "± 240",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2634,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3253,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1111,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 857507,
            "range": "± 15349",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 903085,
            "range": "± 34720",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1939133,
            "range": "± 50019",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5319028,
            "range": "± 13332",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9191830,
            "range": "± 34446",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9575883,
            "range": "± 103022",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 19241803,
            "range": "± 95603",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 55233992,
            "range": "± 110692",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 21239916,
            "range": "± 71377",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 61787214,
            "range": "± 149292",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 77395372,
            "range": "± 593527",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 220604066,
            "range": "± 1796493",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 102,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 98,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 40,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 94,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 68,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1472,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1331,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1600,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 490,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2777,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2234,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 553,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2972,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2536,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 566,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3137,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2671,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 651,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3253,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2802,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 953,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5368,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4994,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1171,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7442,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8088,
            "range": "± 46",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "c9d56392f385b2753f35e78b106aedce29d36ad9",
          "message": "fix(core): read separated calls and chained SQL statements in the 13.1 WAF rules (#1149)\n\n* fix(security): read separated and quoted function calls in the 13.1 WAF rules\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(security): judge WAF call arguments as prose, read comments between words\n\nUnder the 13.1 rules: one separator table per text, a vertical tab as\nwhitespace instead of a second detector run, word pairs with a line or nested\ncomment between them, escaped identifiers, and references to whitespace.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(security): state the measured screening cost\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(security): recognise prose by a positive grammar in the 13.1 WAF rules\n\nRead an argument as prose only when each piece is known, judge bare words\nby the condition before the call, read executable comments both as executed\nand as skipped, treat MariaDB's own form like MySQL's, and store only the\nseparators on which the dialects differ.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* perf(security): match the WAF's statement verbs and dispatch once per byte\n\nRefuses the same texts. A crafted body of `;s` costs less than before the\n13.1 call rules; the slowest crafted 1 MiB body found takes about 220 ms.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(security): split a number from a glued keyword and read truncate without table\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(security): describe the 13.1 text filter as a second layer and its slowest body\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(security): reword two sentences of the truncate tests\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* perf(security): keep the state of the comment reader in place and reuse its memory\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(security): correct the screening time of the slowest body\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(security): cover the changed lines of the text filter that mutants survived\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(security): pin where each piece of an argument ends\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(security): cover a third argument and a comparison behind a value\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(security): cover a word that only starts as into does\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(security): cover a group glued to its operator\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(security): read chained statements with a server's optional words (WAF, 13.1)\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(security): read skipped comments by server version in chained statements (WAF, 13.1)\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(security): cover long and executed comments in chained statements\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): bound the reading of the 13.1 WAF rules by one budget\n\nCharge every reader, look-ahead and comment pass to one budget of steps per\nscreened text (one per JSON body and cookie header) and refuse a text that\nspends it. Read versioned comments once for each server version that reads\nthem apart, and refuse instead of accepting at a limit. Add chained merge,\ndo block, copy with a program and values row. The 13.0 rules are unchanged.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): charge every repeated read of the 13.1 WAF rules\n\n- A run takes steps for each turn, empty or not, forward and backward, and\n  a search takes steps by what it searches; all readings of a JSON body\n  share one budget.\n- Read the comment versions of MySQL 8.1 and later: six digits when a space\n  follows them, five otherwise.\n- Judge a text also with its references to whitespace as they stand, as\n  13.1.0-rc.1 did.\n- Restate the screening cost, as measured on one laptop.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(spec): say which signatures read whitespace references as written\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* perf(core): measure one crafted body just below the WAF's step limit\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* perf(core): scan WAF texts by two bytes, with a scan for each rule set\n\n- Compile the scan and the collapsing once for each rule set, so that the\n  13.0 rules do no work for those added in 13.1.\n- Look further only where two bytes can start a signature.\n- Dismiss a separator at once when no statement or command can follow it.\n- Keep the substring signatures in one list, and the shell commands in a\n  module of their own.\n\nThe verdicts and the steps taken from the budget do not change.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: calibrate the hot-path limits for the rc.2 WAF rules\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): read a number with something glued to it as a name in the 13.1 WAF rules\n\nMySQL and MariaDB take 8h, 5º and $5 as column names, so the text before\nthe call decides, as for any word.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): read six more valid argument forms as SQL in the 13.1 WAF rules\n\nQualified names that start with digits, a dot with a space, the name at,\na prepared parameter, an introducer before a string and a column as the\nsecond argument of benchmark.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(core): say where a unit of hexadecimal letters is refused\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(core): cover the nine firewall mutants that no test noticed\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: split a large mutation diff into up to 24 shards\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T22:11:06-03:00",
          "tree_id": "71711da6bcb7e4fe9fecac9ce4b34b97ee4c814b",
          "url": "https://github.com/Rullst/Rullst/commit/c9d56392f385b2753f35e78b106aedce29d36ad9"
        },
        "date": 1798075470015,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145322,
            "range": "± 8572",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30388,
            "range": "± 103",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2989,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3551,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1364,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 656514,
            "range": "± 2197",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 718767,
            "range": "± 31514",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1718468,
            "range": "± 21009",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5399646,
            "range": "± 29099",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 6984569,
            "range": "± 127322",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 7620341,
            "range": "± 147949",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 18037652,
            "range": "± 73768",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 55806073,
            "range": "± 117510",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 19424425,
            "range": "± 35825",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 59620015,
            "range": "± 232148",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 35454165,
            "range": "± 384175",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 227411314,
            "range": "± 2298061",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 73523339,
            "range": "± 689110",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 222989762,
            "range": "± 1862166",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 110,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 101,
            "range": "± 0",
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
            "value": 90,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1832,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1679,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2002,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 610,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3355,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2766,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 697,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3529,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3014,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 720,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3689,
            "range": "± 212",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3186,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 816,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3834,
            "range": "± 70",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3289,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1205,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5669,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5186,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1508,
            "range": "± 48",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7484,
            "range": "± 177",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 7751,
            "range": "± 27",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "7bb3beb36c49d23dcdaef9e185f48a5ad52796f9",
          "message": "fix: corrections from the final review of 13.1.0-rc.2 (#1153)\n\n* test(orm): compile the parser fuzz target with the option hints it needs\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): report an unhidden password hash to applications on 13.0 and 13.1.0-rc.1\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* refactor(orm): name the new query timeout setting in seconds like the others\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs: say what the honeypot needs under Server and complete the 13.1 upgrade guide\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T23:34:43-03:00",
          "tree_id": "0348e9931ab013c1b3ea9f0f14c1f40d945cc902",
          "url": "https://github.com/Rullst/Rullst/commit/7bb3beb36c49d23dcdaef9e185f48a5ad52796f9"
        },
        "date": 1798080393619,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306649,
            "range": "± 3689",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 37383,
            "range": "± 312",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3710,
            "range": "± 93",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4430,
            "range": "± 167",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1611,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 907253,
            "range": "± 5440",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1005373,
            "range": "± 9027",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2235486,
            "range": "± 7508",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7095234,
            "range": "± 20399",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9453810,
            "range": "± 109243",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10471769,
            "range": "± 41906",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23459650,
            "range": "± 126575",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 74420202,
            "range": "± 166844",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 24583230,
            "range": "± 54408",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 78121353,
            "range": "± 253484",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 42592627,
            "range": "± 393965",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 273882793,
            "range": "± 576188",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 94044479,
            "range": "± 754969",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 293544491,
            "range": "± 1581072",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 132,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 134,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 108,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 106,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2237,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2001,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2465,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 772,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4287,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3411,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 872,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4371,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3767,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 882,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4633,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3957,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 992,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4762,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4030,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1509,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7337,
            "range": "± 86",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6634,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1943,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 9736,
            "range": "± 126",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 10467,
            "range": "± 107",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "ac882187a81096f07ebef76e08276c368af47c42",
          "message": "chore(release): prepare 13.1.0-rc.2 (#1154)\n\n* docs: correct outdated and overstated public statements before 13.1.0-rc.2\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* chore(release): prepare 13.1.0-rc.2\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(release): assemble the 13.1.0-rc.2 changelog and known limitations\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(site): keep the website on the published release until rc.2 is out\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(ci): give the packaged consent consumer the README its test reads\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-24T00:36:46-03:00",
          "tree_id": "2899f948ad20967dccd6796b426b8b2522990e51",
          "url": "https://github.com/Rullst/Rullst/commit/ac882187a81096f07ebef76e08276c368af47c42"
        },
        "date": 1798084989167,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1176831,
            "range": "± 4171",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 39767,
            "range": "± 212",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2602,
            "range": "± 102",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3141,
            "range": "± 71",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1200,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 802377,
            "range": "± 5404",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 869180,
            "range": "± 27616",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1607569,
            "range": "± 11960",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 4906905,
            "range": "± 13914",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8355124,
            "range": "± 24447",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9075385,
            "range": "± 94091",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 16880812,
            "range": "± 207159",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 51024545,
            "range": "± 201102",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 17703170,
            "range": "± 148597",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 54239714,
            "range": "± 146527",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 32649069,
            "range": "± 2192316",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 212271298,
            "range": "± 4119503",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 67868339,
            "range": "± 1102513",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 204499648,
            "range": "± 1346533",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 112,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 99,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 42,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 103,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 77,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1653,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1537,
            "range": "± 66",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1882,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 557,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3160,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2557,
            "range": "± 112",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 647,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3306,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2764,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 672,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3508,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2931,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 801,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3679,
            "range": "± 40",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3065,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1147,
            "range": "± 40",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5458,
            "range": "± 285",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4940,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1418,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7274,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 7664,
            "range": "± 41",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "489e7ad00ffd23781df2b64f493c7ea7bafd56c6",
          "message": "chore(site): build the site with 13.1.0-rc.2 and correct the two-step card (#1157)\n\nmake:mfa writes TOTP codes; it does not write a recovery-code flow.\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-25T01:45:10-03:00",
          "tree_id": "21b5ff239057f4daef35e4459d04a0b0bd5f9114",
          "url": "https://github.com/Rullst/Rullst/commit/489e7ad00ffd23781df2b64f493c7ea7bafd56c6"
        },
        "date": 1798175819724,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145630,
            "range": "± 2052",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30317,
            "range": "± 400",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2908,
            "range": "± 89",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3455,
            "range": "± 66",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1420,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 703293,
            "range": "± 9207",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 776139,
            "range": "± 6379",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1678768,
            "range": "± 9722",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5431677,
            "range": "± 19077",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8494071,
            "range": "± 60844",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9333810,
            "range": "± 81376",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 17730554,
            "range": "± 60250",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 57367130,
            "range": "± 492347",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 19100582,
            "range": "± 107161",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 61048832,
            "range": "± 1372252",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 30500826,
            "range": "± 1668636",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 204605294,
            "range": "± 6838414",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 71844716,
            "range": "± 630208",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 228783098,
            "range": "± 1802418",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 102,
            "range": "± 0",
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
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 91,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 74,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1780,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1641,
            "range": "± 40",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1996,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 604,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3318,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2726,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 673,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3461,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2954,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 724,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3653,
            "range": "± 84",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3111,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 810,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3777,
            "range": "± 59",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3207,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1199,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5574,
            "range": "± 82",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5131,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1532,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7431,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 7822,
            "range": "± 41",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "9480afd93779b5c5ce5456eea91968b5d1a85a99",
          "message": "fix(core): name unknown settings, end unread event streams and send Retry-After (#1158)\n\n* feat(core): name unknown keys of [database] and [security] at start-up and in doctor\n\nRead by the same helper as the [server] keys. A warning, never an error.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): end a server-sent event stream at max_lifetime when its client does not read\n\nThe connection knows the end of the stream it sends and closes when a write\nis still waiting then, with and without [server] limits.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* feat(security): send Retry-After with the 429 of the rate limiters\n\nCore: the seconds until the key's bucket holds a token. Security: until the\nwindow that refused the request ends. Left out where no state tells.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): log unmatched paths beside static/ and warn when a honeypot misses them\n\nThe /static mount answers them when the application has no fallback. It now\nwrites their access-log line, and Server names a HoneypotLayer that does not\nsee them. Also adds the 13.1.0 migration notes of the previous commits.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(core): cover the vectored-write answer of a wrapped connection\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): use the plural in the doctor text about several unknown keys\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(core): check that a starting server names unknown Rullst.toml keys\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(core): say which connections close at a stream's max_lifetime\n\nOne still waiting to write, so also a client slower than the stream. Notes\nthat an upgraded connection no longer downcasts to TokioIo<TcpStream>.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): warn only about honeypot trap paths that are missed\n\nHoneypotLayer hands Core its trap paths; Server asks the router for each one\nand names the first that only the /static mount would answer.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): let the router decide which honeypot traps below /static are missed\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): import ServerConfig only where the server exists\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* chore(ci): raise the binary size budget of the API and Blank starters\n\nMeasured 8.82 and 8.80 MB; 13.1 had used up the limits of November.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-25T03:01:58-03:00",
          "tree_id": "d2592c50f7fd2329022ac0522a3251ff7eced1f1",
          "url": "https://github.com/Rullst/Rullst/commit/9480afd93779b5c5ce5456eea91968b5d1a85a99"
        },
        "date": 1798180128332,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1305626,
            "range": "± 2421",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35898,
            "range": "± 218",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3708,
            "range": "± 114",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4403,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1643,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 944035,
            "range": "± 7467",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1065749,
            "range": "± 6029",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2157996,
            "range": "± 41992",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6795642,
            "range": "± 11438",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9709424,
            "range": "± 169722",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10992002,
            "range": "± 73174",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 22506999,
            "range": "± 293508",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 71710639,
            "range": "± 334357",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 23679346,
            "range": "± 49368",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 75692424,
            "range": "± 352781",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 43338752,
            "range": "± 116805",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 273375592,
            "range": "± 656956",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 92112358,
            "range": "± 11402567",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 283802095,
            "range": "± 1211960",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 123,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 137,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 110,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 109,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2197,
            "range": "± 81",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2008,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2446,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 781,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4139,
            "range": "± 370",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3345,
            "range": "± 66",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 875,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4322,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3770,
            "range": "± 102",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 904,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4531,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3883,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1007,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4742,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4015,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1508,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7108,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6503,
            "range": "± 89",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1898,
            "range": "± 135",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 9714,
            "range": "± 69",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 10229,
            "range": "± 383",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "5a148a1982db2fa68d782b5e3b9273628aaf15d0",
          "message": "fix: fix what applications on 13.1.0-rc.2 found (#1160)\n\n* fix(cli,core): fix what applications on 13.1.0-rc.2 found\n\n- generate:ai-context reads waf_body_exempt_fields as one key\n- waf_body_exempt_fields takes a literal route beside a parameter route\n- upgrade: link the guide without findings, skip quoted workflow names,\n  no behavior advice without a Server\n- docs: head timeout above Caddy keepalive, Nexus columns with code\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core,cli): answer the review of the application findings\n\n- a WAF field exemption with an empty inner segment is refused\n- more tests of the narrower route, in either order of the table\n- only names under `workflows:` are skipped, not every quoted item\n- behavior advice also for apply_security_baseline without Server\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-25T03:42:02-03:00",
          "tree_id": "9c3f9675ae31ece208bbbb131d5f54a1c5ea60cb",
          "url": "https://github.com/Rullst/Rullst/commit/5a148a1982db2fa68d782b5e3b9273628aaf15d0"
        },
        "date": 1798182498424,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1097430,
            "range": "± 5446",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 37240,
            "range": "± 179",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2456,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3008,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1085,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 702772,
            "range": "± 11526",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 766065,
            "range": "± 15671",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1589881,
            "range": "± 39735",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 4589590,
            "range": "± 46456",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7565843,
            "range": "± 27154",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 8193996,
            "range": "± 50267",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 16225121,
            "range": "± 84491",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 48264088,
            "range": "± 112979",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 16624968,
            "range": "± 104232",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 49839328,
            "range": "± 102663",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 35902117,
            "range": "± 95268",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 229265657,
            "range": "± 560135",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 63198119,
            "range": "± 780918",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 190120149,
            "range": "± 1524977",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 100,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 97,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 38,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 92,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 69,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1484,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1356,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1628,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 499,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2795,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2264,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 566,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2925,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2457,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 575,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3088,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2608,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 660,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3195,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2699,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 953,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5045,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4663,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1163,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6796,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 7147,
            "range": "± 59",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "38aaf315360c10f2822575a6d97f6281d25eedc3",
          "message": "fix(core): accept phrases with a plus sign and read a lone percent once (#1163)\n\n* perf(core): read a text once when a percent sign decodes nothing\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): accept a plus sign between words that no database can run\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(security): state how the WAF rules read a plus sign\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): read one more keyword of the WAF prose rule without conclusions\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(core): keep the crafted WAF benchmark bodies on the second decoding pass\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-25T04:39:11-03:00",
          "tree_id": "8adf73d617b593476e72c3d657c2c24076b58ac0",
          "url": "https://github.com/Rullst/Rullst/commit/38aaf315360c10f2822575a6d97f6281d25eedc3"
        },
        "date": 1798185908242,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1088452,
            "range": "± 2852",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 39209,
            "range": "± 329",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2450,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2626,
            "range": "± 89",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1116,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 696504,
            "range": "± 32159",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 702492,
            "range": "± 15821",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1534313,
            "range": "± 35306",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 4586586,
            "range": "± 45003",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 6939524,
            "range": "± 63793",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 7626435,
            "range": "± 38604",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 15873506,
            "range": "± 62616",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 48210061,
            "range": "± 120694",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 16455557,
            "range": "± 71799",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 49922610,
            "range": "± 150705",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 35474997,
            "range": "± 38327",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 227346464,
            "range": "± 705275",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 62356782,
            "range": "± 749551",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 189576117,
            "range": "± 1799736",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 102,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 93,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 38,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 93,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 68,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1454,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1320,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1578,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 493,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2757,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2262,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 555,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2923,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2510,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 580,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3031,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2604,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 654,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3217,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2686,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 961,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5016,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4694,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1190,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6755,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6604,
            "range": "± 37",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "18d4a925df3a5a8c861a440d4206e9cbb57c1200",
          "message": "fix(core): leave identifiers alone and hide long digit runs when masking (#1164)\n\n* fix(core): keep the digits of identifiers when masking card numbers\n\nPII masking read long digit runs inside UUIDs, hexadecimal tokens, signed\nURLs, hashed file names and SVG paths as card numbers. An identifier now ends\na run: it is left unchanged and the digits beside it are masked on their own.\nEvery other run of 13 or more digits is masked as before, with no check digit\ntest, because phone, bank and national numbers rely on it. The Luhn check only\ndecides for hexadecimal keys too short to be recognized by their shape.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): mask a card number with another number beside it in full\n\nA digit run longer than 19 digits kept its digits up to the last 19 visible,\nso a card number followed by a date or by another card stayed partly readable.\nEvery run from 13 digits on now keeps only its last four. The Kani proof of\nthe mask count states the new bound.\n\nReading short hexadecimal keys costs less: the check sums of all card lengths\ncome from one pass, without allocating, and a run inside a key is read once.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(core): cover a digit run that leaves a short key\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): narrow which identifiers the card masking leaves alone\n\nDrop the check digit rule for short hexadecimal keys and all-digit asset\nnames, so numbers with letters beside them stay masked. SVG path data needs\nthe two numbers of its first point and nothing but path data around it; its\ndecimals may have any length. Read quote entities that are escaped more than\nonce, so masking an escaped page equals escaping the masked text.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(security): correct how to keep a page out of the PII masking\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): end the card masking loops whatever a token holds\n\nThe scan of a digit run always moves ahead, and the escapes before an\nattribute are counted instead of taken off one by one. The results are the\nsame. Tests cover the last number of a path and a command behind a run.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(changelog): name the masking page without a relative link\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-25T05:16:51-03:00",
          "tree_id": "cb532f38853284f68937779acb44d26549c99387",
          "url": "https://github.com/Rullst/Rullst/commit/18d4a925df3a5a8c861a440d4206e9cbb57c1200"
        },
        "date": 1798187534396,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1305832,
            "range": "± 33877",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35198,
            "range": "± 1197",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3689,
            "range": "± 270",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3910,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1606,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 949481,
            "range": "± 8526",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1033473,
            "range": "± 12756",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2363102,
            "range": "± 40648",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7004046,
            "range": "± 11677",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9835598,
            "range": "± 59712",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10654969,
            "range": "± 132940",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 24670839,
            "range": "± 130187",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 74431396,
            "range": "± 901390",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25827570,
            "range": "± 214174",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 77785599,
            "range": "± 423602",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 43697265,
            "range": "± 251173",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 282105764,
            "range": "± 1904942",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 99454029,
            "range": "± 783032",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 289191095,
            "range": "± 1601144",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 120,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 131,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 109,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 102,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2169,
            "range": "± 58",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1958,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2452,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 749,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4092,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3237,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 833,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4323,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3639,
            "range": "± 54",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 873,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4517,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3832,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 971,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4773,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3898,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1458,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7139,
            "range": "± 77",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6507,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1845,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 9992,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9571,
            "range": "± 54",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "3c0805bcc28d30a690c150bf3e8c4f1f3750fb62",
          "message": "fix(cli,orm): keep project code in migrations and write formatted, portable code (#1162)\n\n* fix(cli): format the Rust code that generators write\n\nFiles a command creates, and edited files that were formatted before it,\npass cargo fmt --check right after the command.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): call Acquire::begin by its path in derived code\n\nA file that imports sqlx::Connection next to derive(Orm) failed with an\nambiguous begin.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): keep stored system messages in the chat session history\n\nhistory() returns the newest 100 rows and the newest 10 system rows older\nthan those, 110 at most.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): do not warn about unset Nexus credentials in development\n\ndoctor reports a note when both keys are unset and the environment is\ndevelopment or test; any other case still warns.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(studio): announce Studio only once its listener is bound\n\nrun_studio prints the address after binding; the starters no longer print\nit before the start.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* feat(cli): name the missing orm feature after model and db commands\n\nmake:model, make:resource, make:migration, generate:models and db:* said\nnothing in a project without the feature their code needs.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs: SRI helper use, vector index queries and bug-report in the issue form\n\nCall the SRI helpers once, order by distance with a limit to use a vector\nindex, and attach the output of cargo rullst bug-report.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: compile affected fuzz targets and run the packaged distribution on its inputs\n\nPull requests compile the fuzz packages that build a changed file, and run\nthe packaged distribution when they change a file that job copies.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): write the CHECK of enum_col last in the column definition\n\nMariaDB refuses NOT NULL, DEFAULT and UNIQUE after a CHECK (error 1064).\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): index the messages that the chat session history reads\n\nWithout an index on (session_id, id) the query for system rows read every\nconversation.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): keep CRLF endings and refuse empty rustfmt output\n\nFiles are compared and formatted with LF. A rustfmt that hung is not started\nagain by the same command.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): skip the orm hint when an own feature enables it\n\nA project feature such as db = [\"rullst/orm\"] may be on.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(spec): Studio prints its address once it listens\n\nThe starters print none themselves.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: cover the inherited manifest and every script the packaged job uses\n\nThe root Cargo.toml selects every fuzz package; the packaged-distribution\nfilter follows the job text, its scripts and their imports.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: select the packaged job for deleted inputs, its action and the env\n\nA copy command the parser does not know is an error.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(cli): give each chat contract its own binary\n\nThe two tests share a target directory.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): compare rustfmt output as LF under a newline_style\n\nnewline_style = \"Windows\" made every existing file look unformatted.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): keep the project code of get_migrations()\n\nSingle entries and pub mod lines are added and removed. A body that is not one\nlist is left alone and the command fails with the lines to add.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): keep a mod.rs that make:migration did not write\n\nIt is replaced only when it is as generated; otherwise the command returns the\nlines to add.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): only append to a migration index the project edited\n\nNothing there is changed or removed, and a migration the file names elsewhere is\nreported. mod.rs is parsed before the first write.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): see a migration declared through a path attribute as named\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-25T05:34:00-03:00",
          "tree_id": "a55b792df077b56fc38735354171f1cb9a857696",
          "url": "https://github.com/Rullst/Rullst/commit/3c0805bcc28d30a690c150bf3e8c4f1f3750fb62"
        },
        "date": 1798188696800,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1400620,
            "range": "± 8115",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 48035,
            "range": "± 351",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3263,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3428,
            "range": "± 40",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1403,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 940511,
            "range": "± 5436",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1002057,
            "range": "± 6436",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2077245,
            "range": "± 11073",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6185989,
            "range": "± 62118",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 10388884,
            "range": "± 136500",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10957256,
            "range": "± 135647",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 22076153,
            "range": "± 74964",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 64670717,
            "range": "± 721050",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 22813957,
            "range": "± 84902",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 67643782,
            "range": "± 1083914",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 49362471,
            "range": "± 934625",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 294438794,
            "range": "± 4132914",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 85345330,
            "range": "± 515930",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 253950231,
            "range": "± 3881912",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 131,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 118,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 51,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 123,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 91,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1919,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1771,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2155,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 635,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3668,
            "range": "± 105",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2834,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 732,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3795,
            "range": "± 40",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3133,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 744,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3973,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3284,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 862,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4189,
            "range": "± 64",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3404,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1244,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6453,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5605,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1531,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8655,
            "range": "± 291",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8253,
            "range": "± 99",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "43b41308ef72dbceb86f39553f7016ee43ad452b",
          "message": "fix: keep quotas, sessions and restores right under concurrent requests (#1161)\n\n* fix(capital): repeat quota transactions refused on MySQL and MariaDB\n\nSqlQuotaStore::reserve and release repeat a transaction that failed with 1213\nor 1020, at most nine times, at READ COMMITTED. A caller-owned transaction is\nnever repeated. LimitExceeded reads the used count with a lock, because a\nsnapshot could report an old one.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): keep every file of the database a failed SQLite restore examined\n\n- count -wal, -shm and -journal in the free-space check\n- copy files without a SQLite header before opening them, and close the\n  examining connection without a checkpoint or -wal deletion\n- remove what a failed safety copy wrote\n- hold the database's name with a directory while leftover sidecar files are\n  set aside, and never put them beside a database that appeared\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(connect): keep the limit of a replacing challenge store under concurrent saves\n\nSaves near max_entries take turns: advisory locks on PostgreSQL, rows deleted\nin the same transaction on MySQL and MariaDB. Saves far from it share a turn.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(core): capture logs whatever thread reaches a call site first\n\nWith one subscriber alive, tracing asks only the registering thread's default,\nso a parallel test could turn the drain deadline warning off for the process.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(connect): build the challenge store without PostgreSQL and MySQL\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(capital): repeat webhook claims and releases refused on MySQL and MariaDB\n\nA release that InnoDB ended as a deadlock left the claim of a failed delivery\nbehind, so the provider's retry was refused as a replay.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(core): refuse a sidecar file whose size cannot be read\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(capital): refuse a webhook claim whose stored profile differs\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* revert(connect): undo f4ae1d3cb with the exact challenge limit\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* revert(connect): take the exact challenge limit out again\n\nReverts bc1670ce8: a full store took far fewer saves per second.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(connect): state how far concurrent saves pass the challenge limit\n\nAt most one less than the connections they use; a server test checks it\nand that the next save returns the store to the limit.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(core): say why closing without a checkpoint needs the SQLite call\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): notice an application on an empty database before a restore\n\nA restore did not open an empty file that has sidecar files, so it\nmissed an application holding it. It now opens the file under a second\nname (exclusive access on Windows), and treats files that change\nduring their copy as in use. A failed VACUUM INTO also removes the\njournal of its partial file, and an empty directory left by an\ninterrupted restore is named in the error.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): begin a repeated transaction in two round trips\n\nA KILL QUERY between the two statements of one packet makes MySQL and\nMariaDB announce a second answer and never send it, and SQLx waits for\nit without a limit. The isolation level is now sent before the BEGIN,\nin the same task; Connect's MySQL challenge store does the same. The\nrelease hook of an Orm::init pool can now be given to another pool, and\nthe conflict number comes from the driver's error, not from its text.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(capital,ai): keep MySQL pools usable after cancelled calls\n\nThe pools that SqlQuotaStore, SqlWebhookReplayStore and SqlChatMemory\nopen get the release hook of an Orm::init pool: a connection that owes\nanswers it never receives is closed after 5 s. For a pool of the\napplication, from_pool says what it needs. rullst-ai's sql-memory now\nuses rullst-orm, without a driver feature.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(capital): report a claim that its release did not delete\n\nMariaDB can answer a DELETE stopped by KILL QUERY with zero rows and no\nerror. The release now locks the claim first on MySQL and MariaDB, so a\nclaim it found and could not delete is an error, not one released\nbefore; the webhook store does the same. A failed release of a webhook\nclaim is logged. A refused reservation no longer reads the count twice.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(ai): use many new pools to check cancelled chat-memory calls\n\nA connection can only be lost while a statement is prepared on it for\nthe first time. Without the hook the check fails on MySQL 8.4.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(orm,core): cover the shared release hook and the file check\n\nUnit tests for the survivors of the mutation run: a connection with an\nopen transaction is closed on release, and a database file that cannot\nbe examined is an error.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(capital): do not take a stopped UPDATE for a reached limit\n\nMariaDB can answer an UPDATE stopped by KILL QUERY with zero rows and no\nerror, and reserve then refused a request within the limit. A row that\nthe transaction holds and could not change is now an unavailable store,\nin every statement of a reservation and a release. The release moves to\nits own file.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(capital): release a webhook claim with one statement again\n\nLocking the claim before its DELETE met many more deadlocks: on MariaDB\none release in about 600 test runs used up its ten attempts, and the\nevent was lost. The DELETE commits by itself again; when it reports zero\nrows, a read tells whether the claim is still there, which is an error.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* refactor(capital): read a webhook claim only after a release of zero rows\n\nSame behaviour. The early return left a mutant that no test can tell\nfrom the code.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(capital): remove the claim of every refused reservation\n\nOn PostgreSQL, and everywhere for a request above the whole limit, a\ncaller that committed after LimitExceeded kept a claim without units.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): look at the file times again after the check of an empty database\n\nAn application that writes while the restore looks into the empty file is\nthen noticed; fewer steps remain between the last check and the swap.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(orm,connect): say which transaction a left isolation level reaches\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai,connect): tell a stopped statement from a missing row\n\nMariaDB can answer a stopped UPDATE or DELETE with zero rows and no\nerror. The chat memory reads the conversation again; the challenge store\nholds the row lock, so zero rows mean that the DELETE did not run.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(auth): repeat a sign-in that a concurrent one refused on MySQL and MariaDB\n\nDeadlocks (1213) and MariaDB's 1020 answered Unavailable. Since the\nprune left the sign-in transaction, two sign-ins of an account at its\nlimit met 1020 nearly every time with innodb_snapshot_isolation=ON.\nPool-level revocations repeat too. The contract also runs on MariaDB.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* refactor(auth): test the repeat of refused session writes by itself\n\nThe loop is one function with unit tests, so the diff mutation run covers\nit without a server. A trigger that refuses the first DELETE covers its\nuse for the prune and the revocations on MySQL and MariaDB.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(media): give the operation timeout tests room on slow machines\n\nAn update of 5.6 s had 400 ms left of its 6 s timeout. The update now\ntakes 21 s, longer than the default timeout, and has 90 s. The lease\ntests wait until the provider holds the update instead of 300 ms.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(changelog): describe the stopped statements per store\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(auth): read the sessions to evict in one statement\n\nA count and a list read apart can disagree at READ COMMITTED when another\nsign-in commits in between, and too many sessions were evicted. The server\ncontracts remove sessions between the two reads.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: reserve host ports for test containers\n\nDocker tries ten host ports in a row from 32768 on, the range of outgoing\nconnections. With 26,500 closed connections to a container, 8 of 16 new\ncontainers failed with 'address already in use', and none with the first\n1,000 ports reserved. The cancelled-call tests close many connections.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(auth): look for the sessions again after a revocation of none\n\nOn MySQL and MariaDB a revocation whose DELETE changed no row looks for\nthe sessions with a locking read. When some are stored it deletes again,\nup to twice, and then returns Unavailable. On the caller's connection it\nlooks once and does not repeat.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: reserve the host ports before the first test container\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): keep AiCancellation unwind safe with every Tokio feature\n\nsql-memory now depends on rullst-orm, which enables the parking_lot locks\nof Tokio, and those implement neither unwind trait.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* chore(ai): list the unwind traits of AiCancellation as explicit\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(auth): check the look after a session DELETE without a server\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-25T06:08:24-03:00",
          "tree_id": "073049ceed0ceadb0b86e8a75bc7ebf858fdd8db",
          "url": "https://github.com/Rullst/Rullst/commit/43b41308ef72dbceb86f39553f7016ee43ad452b"
        },
        "date": 1798190718498,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1100996,
            "range": "± 3316",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 41293,
            "range": "± 430",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2505,
            "range": "± 87",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2642,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1075,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 714418,
            "range": "± 15882",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 753003,
            "range": "± 22715",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1564010,
            "range": "± 23305",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 4723943,
            "range": "± 81077",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7351137,
            "range": "± 81070",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 8055635,
            "range": "± 45345",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 16061423,
            "range": "± 107896",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 48855660,
            "range": "± 126206",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 16766176,
            "range": "± 93989",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 50714764,
            "range": "± 130319",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 38935834,
            "range": "± 147079",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 244917410,
            "range": "± 611688",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 62860287,
            "range": "± 343971",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 191816647,
            "range": "± 1832330",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 100,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 97,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 38,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 92,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 68,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1452,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1315,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1604,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 485,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2822,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2201,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 547,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2936,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2442,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 562,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3089,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2578,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 662,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3227,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2692,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 960,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5035,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4622,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1185,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6851,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6640,
            "range": "± 35",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "81341c9b61279b4399f9fb538665f476cdc25b86",
          "message": "feat(core): log the first cleartext HTTP/2 connection that the limits close (#1165)\n\nAlso say in the documentation that a chat history needs a route exemption\nand that the AI guardrail judges earlier replies.\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-25T07:19:15-03:00",
          "tree_id": "e7c741d04360df0358c7973702e59561ad2bb7e6",
          "url": "https://github.com/Rullst/Rullst/commit/81341c9b61279b4399f9fb538665f476cdc25b86"
        },
        "date": 1798194554959,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1093630,
            "range": "± 3229",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 34060,
            "range": "± 469",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2527,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2669,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1087,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 698644,
            "range": "± 14067",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 756620,
            "range": "± 12164",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1574816,
            "range": "± 15692",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 4539028,
            "range": "± 48327",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7251223,
            "range": "± 26003",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 7863416,
            "range": "± 38425",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 15386560,
            "range": "± 46748",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 47440250,
            "range": "± 159440",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 16126646,
            "range": "± 46686",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 49208353,
            "range": "± 177402",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 38123378,
            "range": "± 63355",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 243831937,
            "range": "± 514874",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 60504277,
            "range": "± 641152",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 189138909,
            "range": "± 1221504",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 100,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 98,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 38,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 93,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 68,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1491,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1351,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1595,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 508,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2761,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2239,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 556,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2897,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2465,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 570,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3096,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2562,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 660,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3166,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2653,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 967,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4963,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4599,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1191,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6725,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6583,
            "range": "± 82",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "f42cb830b56c37638c4f53a1e9bdd08eac85a5b5",
          "message": "fix: read large prompts, hashes and attachments off the async workers (#1166)\n\n* fix(cli): format the Rust code that generators write\n\nFiles a command creates, and edited files that were formatted before it,\npass cargo fmt --check right after the command.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): call Acquire::begin by its path in derived code\n\nA file that imports sqlx::Connection next to derive(Orm) failed with an\nambiguous begin.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): keep stored system messages in the chat session history\n\nhistory() returns the newest 100 rows and the newest 10 system rows older\nthan those, 110 at most.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): do not warn about unset Nexus credentials in development\n\ndoctor reports a note when both keys are unset and the environment is\ndevelopment or test; any other case still warns.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(studio): announce Studio only once its listener is bound\n\nrun_studio prints the address after binding; the starters no longer print\nit before the start.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* feat(cli): name the missing orm feature after model and db commands\n\nmake:model, make:resource, make:migration, generate:models and db:* said\nnothing in a project without the feature their code needs.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs: SRI helper use, vector index queries and bug-report in the issue form\n\nCall the SRI helpers once, order by distance with a limit to use a vector\nindex, and attach the output of cargo rullst bug-report.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: compile affected fuzz targets and run the packaged distribution on its inputs\n\nPull requests compile the fuzz packages that build a changed file, and run\nthe packaged distribution when they change a file that job copies.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): write the CHECK of enum_col last in the column definition\n\nMariaDB refuses NOT NULL, DEFAULT and UNIQUE after a CHECK (error 1064).\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): index the messages that the chat session history reads\n\nWithout an index on (session_id, id) the query for system rows read every\nconversation.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): keep CRLF endings and refuse empty rustfmt output\n\nFiles are compared and formatted with LF. A rustfmt that hung is not started\nagain by the same command.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): skip the orm hint when an own feature enables it\n\nA project feature such as db = [\"rullst/orm\"] may be on.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(spec): Studio prints its address once it listens\n\nThe starters print none themselves.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: cover the inherited manifest and every script the packaged job uses\n\nThe root Cargo.toml selects every fuzz package; the packaged-distribution\nfilter follows the job text, its scripts and their imports.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* ci: select the packaged job for deleted inputs, its action and the env\n\nA copy command the parser does not know is an error.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(cli): give each chat contract its own binary\n\nThe two tests share a target directory.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): compare rustfmt output as LF under a newline_style\n\nnewline_style = \"Windows\" made every existing file look unformatted.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): keep the project code of get_migrations()\n\nSingle entries and pub mod lines are added and removed. A body that is not one\nlist is left alone and the command fails with the lines to add.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(security): inspect large AI request bodies on the blocking pool\n\nai_firewall_middleware parsed and inspected bodies of up to 1 MiB on the\nasync worker (up to 42 ms). Bodies over 64 KiB now go to the places\nRaspSecurityLayer uses; one that is not inspected to its end gets 503.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): read large texts away from the async worker threads\n\nThe async calls of the clients, providers, stateful chat, RAG pipeline and\nevaluator read text over 2 KiB on a thread of its own, one per CPU at a\ntime, with the verdicts of the synchronous guardrail. A reading that does\nnot finish is an error and nothing is sent.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(security): pin where and how many large AI bodies are inspected\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(ai): make the off-worker tests independent of thread timing\n\nA reading can end before its caller first waits: hold every permit, compare\nthread ids, or try again instead of expecting one pending poll.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(orm): keep a mod.rs that make:migration did not write\n\nIt is replaced only when it is as generated; otherwise the command returns the\nlines to add.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): only append to a migration index the project edited\n\nNothing there is changed or removed, and a migration the file names elsewhere is\nreported. mod.rs is parsed before the first write.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): see a migration declared through a path attribute as named\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): queue large texts so that no waiting caller owns a place\n\nA freed semaphore permit belongs to the first waiter even when nothing\npolls it, so a program that held unpolled calls stopped every reading of\nthe process. A queue in Core hands the work to its own threads: shortest\nfirst, every fourth one the oldest. Cancelling a stream now also ends the\nwait of a built-in provider.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(auth,mail): run password hashes and attachment scans from the queue\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(cli): judge generated chat messages away from the async worker\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs: describe the queue for large texts, hashes and scans\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(ai): bound how long shorter texts pass a longer one by time\n\nTaking the oldest text every fourth time counted takes, not cost: next to\nlong slow chats ordinary prompts still waited as in arrival order. Work is\nnow due a delay after it arrives, by its size and at most ten seconds.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(core): let a caller without a thread leave the rest of the queue to others\n\nWhen no thread can be started, the caller ran every waiting work on its own\nasync worker. It now stops once its own work was taken and another thread is\ncounted. A panic payload whose Drop panics no longer costs a place.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs: state the paused clock, in-process router and chat check limits\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs: name attachments, own-router waits and a concurrency limit\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs: describe the paused clock, in-place reading and unread texts exactly\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-25T07:45:13-03:00",
          "tree_id": "c728fc326cad14d89979219de79cc14a583e2a0b",
          "url": "https://github.com/Rullst/Rullst/commit/f42cb830b56c37638c4f53a1e9bdd08eac85a5b5"
        },
        "date": 1798196133014,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306044,
            "range": "± 2811",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35260,
            "range": "± 255",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3645,
            "range": "± 108",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3841,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1629,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 914425,
            "range": "± 5016",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 987358,
            "range": "± 6316",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2330755,
            "range": "± 5984",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6982582,
            "range": "± 68964",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9363301,
            "range": "± 52312",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10077404,
            "range": "± 29202",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 24337189,
            "range": "± 45241",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 73530595,
            "range": "± 167169",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25167918,
            "range": "± 30454",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 77236566,
            "range": "± 1452889",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 43158940,
            "range": "± 463441",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 277393796,
            "range": "± 634662",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 97962658,
            "range": "± 921339",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 286157136,
            "range": "± 1139801",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 121,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 132,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 42,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 107,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 106,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2203,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2005,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2456,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 774,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4130,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3302,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 859,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4339,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3711,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 893,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4534,
            "range": "± 52",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3830,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1004,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4697,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3945,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1491,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7203,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6512,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1828,
            "range": "± 54",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 9940,
            "range": "± 70",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9326,
            "range": "± 40",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "78802bd56e92ff169f566ca5f6c8fe250df7460c",
          "message": "fix(core): free what a panicking work leaves in the work queue (#1167)\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-25T09:15:30-03:00",
          "tree_id": "270012e26f9044b7eeca363130eed92eb9ba6e3a",
          "url": "https://github.com/Rullst/Rullst/commit/78802bd56e92ff169f566ca5f6c8fe250df7460c"
        },
        "date": 1798201757282,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1305463,
            "range": "± 12455",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35127,
            "range": "± 2686",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3664,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3905,
            "range": "± 135",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1619,
            "range": "± 107",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 902965,
            "range": "± 4877",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1019676,
            "range": "± 12111",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2328141,
            "range": "± 29641",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7354089,
            "range": "± 66434",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9526357,
            "range": "± 175339",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10857816,
            "range": "± 133485",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 25068912,
            "range": "± 91126",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 76781678,
            "range": "± 767551",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25831974,
            "range": "± 59984",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 79489522,
            "range": "± 145969",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 44733559,
            "range": "± 184676",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 279272159,
            "range": "± 686561",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 97600354,
            "range": "± 660766",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 295847236,
            "range": "± 33040695",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 121,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 134,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 110,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 109,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2197,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1971,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2404,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 753,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4148,
            "range": "± 48",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3334,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 853,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4337,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3613,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 886,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4604,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3845,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 981,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4697,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3886,
            "range": "± 46",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1485,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7287,
            "range": "± 89",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6569,
            "range": "± 60",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1840,
            "range": "± 74",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 9895,
            "range": "± 399",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9330,
            "range": "± 68",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "91430fdd77167cb9ad9bf7136209ad3323a63a58",
          "message": "feat(macros): check the links SVG animations write in html! (#1168)\n\n* feat(macros): check the links SVG animations write in html!\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* fix(macros): name core's matches in the animation guard and correct its docs\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* test(macros): cover a template whose only animation value is conditional\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-25T10:53:37-03:00",
          "tree_id": "d04cdc9fadecaa4cfe271cf1311dac0668bbbc14",
          "url": "https://github.com/Rullst/Rullst/commit/91430fdd77167cb9ad9bf7136209ad3323a63a58"
        },
        "date": 1798208263640,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1305991,
            "range": "± 2268",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35271,
            "range": "± 482",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3661,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3957,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1647,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 908253,
            "range": "± 3885",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1026544,
            "range": "± 25974",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2313216,
            "range": "± 8536",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7174366,
            "range": "± 15717",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9501494,
            "range": "± 144054",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10641620,
            "range": "± 141428",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 24441778,
            "range": "± 105220",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 76237565,
            "range": "± 171476",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25819097,
            "range": "± 56701",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 79486588,
            "range": "± 75657",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 44301150,
            "range": "± 193817",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 281436632,
            "range": "± 3166619",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 97227552,
            "range": "± 655916",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 294786005,
            "range": "± 1368399",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 121,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 132,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 109,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 109,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2154,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1973,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2434,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 749,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4078,
            "range": "± 110",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3269,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 840,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4309,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3576,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 878,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4508,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3807,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 965,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4697,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3951,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1469,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7000,
            "range": "± 59",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6465,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1868,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 9746,
            "range": "± 83",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9342,
            "range": "± 115",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "080a56930f2e8dc6276c7b2afd01c2a3ca529255",
          "message": "chore(release): prepare 13.1.0 (#1169)\n\n* test(cli): accept the privacy requirement a stable CLI writes\n\nA stable CLI writes `rullst-privacy = \"13.1.0\"`, not `=13.1.0`: the\nconsumer test and the packaged-distribution check expected the exact pin\nof a prerelease. Add upgrade cases from 13.1.0-rc.2 to 13.1.0.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* chore(release): prepare 13.1.0\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* docs(release): assemble the 13.1.0 changelog and known limitations\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-25T12:47:50-03:00",
          "tree_id": "8badebe3cc3fbdb0881a77a81700dce96420d924",
          "url": "https://github.com/Rullst/Rullst/commit/080a56930f2e8dc6276c7b2afd01c2a3ca529255"
        },
        "date": 1798214616676,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306180,
            "range": "± 24019",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35206,
            "range": "± 203",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3661,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3914,
            "range": "± 524",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1620,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 949853,
            "range": "± 9815",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1053484,
            "range": "± 7778",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2332924,
            "range": "± 57830",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7191678,
            "range": "± 31511",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9640435,
            "range": "± 87799",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 11007838,
            "range": "± 207072",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 24393863,
            "range": "± 42340",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 76444350,
            "range": "± 233750",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25764941,
            "range": "± 16098",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 79434458,
            "range": "± 1061520",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 44322390,
            "range": "± 160577",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 279403551,
            "range": "± 697238",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 97089292,
            "range": "± 990715",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 295254051,
            "range": "± 1120849",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 121,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 133,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 110,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 109,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2206,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1997,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2430,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 758,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4167,
            "range": "± 120",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3258,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 916,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4335,
            "range": "± 91",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3615,
            "range": "± 127",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 899,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4581,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3804,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 995,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4660,
            "range": "± 180",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3885,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1509,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7299,
            "range": "± 66",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6563,
            "range": "± 76",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1876,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 10106,
            "range": "± 74",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9546,
            "range": "± 55",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "e2221b59c7becb5ce31831dc8e642872dd49bf4b",
          "message": "chore(release): record 13.1.0 and build the site with it (#1171)\n\n* chore(release): record 13.1.0 publication\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n* chore(site): build the site with 13.1.0\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-26T08:03:37-03:00",
          "tree_id": "36735c6512346aad2bdb0bfb31e3ac7c752cb2e7",
          "url": "https://github.com/Rullst/Rullst/commit/e2221b59c7becb5ce31831dc8e642872dd49bf4b"
        },
        "date": 1798283933219,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145826,
            "range": "± 12882",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30413,
            "range": "± 216",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3024,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3223,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1381,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 677809,
            "range": "± 6140",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 747603,
            "range": "± 10277",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1784595,
            "range": "± 45658",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5501366,
            "range": "± 66152",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7726243,
            "range": "± 146367",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 8730609,
            "range": "± 153406",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 18426515,
            "range": "± 44370",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 57726678,
            "range": "± 986316",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 19475480,
            "range": "± 79196",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 60203300,
            "range": "± 108558",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 35352375,
            "range": "± 646610",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 229985464,
            "range": "± 1943144",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 76114138,
            "range": "± 927396",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 230037516,
            "range": "± 958632",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 138,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 100,
            "range": "± 5",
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
            "value": 92,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 76,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1866,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1663,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2022,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 596,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3317,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2752,
            "range": "± 88",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 677,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3488,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2983,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 715,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3633,
            "range": "± 135",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3156,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 800,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3720,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3250,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1203,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5630,
            "range": "± 84",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5123,
            "range": "± 69",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1496,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7413,
            "range": "± 218",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 7248,
            "range": "± 95",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "d4d25d6519948575443142e858c2a4a28df05a2f",
          "message": "docs(site): update the city of the capoeira classes (#1172)\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-27T08:49:55-03:00",
          "tree_id": "6a1b76c57ed295e86ffc0d6a4f428d546fa42ec0",
          "url": "https://github.com/Rullst/Rullst/commit/d4d25d6519948575443142e858c2a4a28df05a2f"
        },
        "date": 1798373089324,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1307594,
            "range": "± 5707",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35174,
            "range": "± 477",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3754,
            "range": "± 189",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 4023,
            "range": "± 70",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1678,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 969983,
            "range": "± 8409",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1077785,
            "range": "± 39592",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2325008,
            "range": "± 25587",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7167935,
            "range": "± 11110",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9927622,
            "range": "± 66254",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 11157676,
            "range": "± 49682",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 24477659,
            "range": "± 1377645",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 76100121,
            "range": "± 257968",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25889082,
            "range": "± 176415",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 79547462,
            "range": "± 143841",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 44337172,
            "range": "± 86804",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 280701837,
            "range": "± 931875",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 98209752,
            "range": "± 11931653",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 295010107,
            "range": "± 1094618",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 121,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 133,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 110,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 109,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2157,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1954,
            "range": "± 70",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2407,
            "range": "± 115",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 749,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4118,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3326,
            "range": "± 53",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 852,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4350,
            "range": "± 48",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3618,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 894,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4573,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3866,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 993,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4673,
            "range": "± 67",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3942,
            "range": "± 29",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1486,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7085,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6456,
            "range": "± 341",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1849,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 9827,
            "range": "± 92",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9439,
            "range": "± 97",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "name": "@venelouis",
            "username": "venelouis",
            "email": "37526748+venelouis@users.noreply.github.com"
          },
          "committer": {
            "name": "GitHub",
            "username": "web-flow",
            "email": "noreply@github.com"
          },
          "id": "d4d25d6519948575443142e858c2a4a28df05a2f",
          "message": "docs(site): update the city of the capoeira classes (#1172)\n\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-27T11:49:55Z",
          "url": "https://github.com/Rullst/Rullst/commit/d4d25d6519948575443142e858c2a4a28df05a2f"
        },
        "date": 1798463087021,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1088383,
            "range": "± 4479",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 37182,
            "range": "± 100",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2489,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2667,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1073,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 685396,
            "range": "± 11189",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 747215,
            "range": "± 26373",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1523870,
            "range": "± 30268",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 4679162,
            "range": "± 73472",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 7149129,
            "range": "± 16318",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 7796765,
            "range": "± 69957",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 15874400,
            "range": "± 50391",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 48176722,
            "range": "± 130857",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 16327979,
            "range": "± 48631",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 49767346,
            "range": "± 71565",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 35917342,
            "range": "± 38801",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 226791707,
            "range": "± 347627",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 61352499,
            "range": "± 835142",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 190649453,
            "range": "± 1228313",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 104,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 93,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 38,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 91,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 68,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1456,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1319,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1605,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 488,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2811,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2286,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 557,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2928,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2475,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 571,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3076,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2596,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 670,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3153,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2659,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 947,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4959,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4648,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1178,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6703,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6582,
            "range": "± 23",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "49699333+dependabot[bot]@users.noreply.github.com",
            "name": "dependabot[bot]",
            "username": "dependabot[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "030507a1bc63fb02a6e343053ae913423cb9efe8",
          "message": "chore(deps): bump printpdf from 0.13.1 to 0.14.0 (#1179)\n\nBumps [printpdf](https://github.com/fschutt/printpdf) from 0.13.1 to 0.14.0.\n- [Release notes](https://github.com/fschutt/printpdf/releases)\n- [Changelog](https://github.com/fschutt/printpdf/blob/master/CHANGELOG.md)\n- [Commits](https://github.com/fschutt/printpdf/compare/v0.13.1...v0.14.0)\n\n---\nupdated-dependencies:\n- dependency-name: printpdf\n  dependency-version: 0.14.0\n  dependency-type: direct:production\n  update-type: version-update:semver-minor\n...\n\nSigned-off-by: dependabot[bot] <support@github.com>\nCo-authored-by: dependabot[bot] <49699333+dependabot[bot]@users.noreply.github.com>",
          "timestamp": "2027-01-02T01:39:58Z",
          "tree_id": "b5af9942c7e4f3458a68b8129220205481b9fbbe",
          "url": "https://github.com/Rullst/Rullst/commit/030507a1bc63fb02a6e343053ae913423cb9efe8"
        },
        "date": 1798854829185,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306659,
            "range": "± 26074",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 35205,
            "range": "± 745",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3692,
            "range": "± 361",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3950,
            "range": "± 69",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1660,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 911471,
            "range": "± 9294",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1023942,
            "range": "± 9139",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2329268,
            "range": "± 14042",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7224929,
            "range": "± 48306",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9419102,
            "range": "± 78869",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10663913,
            "range": "± 106979",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 24535587,
            "range": "± 161303",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 76172389,
            "range": "± 467817",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25898211,
            "range": "± 285231",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 79787641,
            "range": "± 195302",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 44568278,
            "range": "± 530139",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 280428990,
            "range": "± 1735870",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 97518094,
            "range": "± 874755",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 296205539,
            "range": "± 1013972",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 122,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 133,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 110,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 109,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2233,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 2051,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2463,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 745,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4143,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3284,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 845,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4370,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3658,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 880,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4640,
            "range": "± 46",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3981,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 1001,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4757,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 4067,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1479,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7291,
            "range": "± 69",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6698,
            "range": "± 99",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1960,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 9833,
            "range": "± 83",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9452,
            "range": "± 194",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "fb7fbb77a980035736b88613899865e5935cc0e6",
          "message": "ci(deps): bump the CI tool actions and sync the generated workflow (#1185)\n\n* ci(deps): bump the CI tool actions and sync the generated workflow\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r\n\n* docs(roadmap): name 13.1.1 as the next release\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r\n\n---------\n\nCo-authored-by: Claude <noreply@anthropic.com>",
          "timestamp": "2027-01-02T02:12:44Z",
          "tree_id": "bbe832aeb6a09b8c126b47b7e1a7385585130d20",
          "url": "https://github.com/Rullst/Rullst/commit/fb7fbb77a980035736b88613899865e5935cc0e6"
        },
        "date": 1798856825686,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1157709,
            "range": "± 9874",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 29772,
            "range": "± 311",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2474,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2633,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1173,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 607438,
            "range": "± 5811",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 670978,
            "range": "± 6685",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1322882,
            "range": "± 10020",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 3962190,
            "range": "± 33705",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 6330285,
            "range": "± 38428",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 6984981,
            "range": "± 64186",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 13666509,
            "range": "± 179051",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 42209938,
            "range": "± 383137",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 15542027,
            "range": "± 190875",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 47875197,
            "range": "± 453584",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 26544961,
            "range": "± 208910",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 179467145,
            "range": "± 1834106",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 59407226,
            "range": "± 1265888",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 178188945,
            "range": "± 1214689",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 111,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 91,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 40,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 101,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 78,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1635,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1444,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1748,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 545,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2989,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2386,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 592,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3136,
            "range": "± 66",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2636,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 640,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3249,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2754,
            "range": "± 53",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 725,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3433,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2842,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1077,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4867,
            "range": "± 105",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4345,
            "range": "± 76",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1331,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6533,
            "range": "± 81",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6257,
            "range": "± 84",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "af067124c5199fdb93ce51b5be55f71c66cfb707",
          "message": "fix(capital): give quota units back when SQLite releases run at once (#1186)\n\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r\n\nCo-authored-by: Claude <noreply@anthropic.com>",
          "timestamp": "2027-01-02T02:46:46Z",
          "tree_id": "889b296cf1f30861f197f72e922619352b4064ba",
          "url": "https://github.com/Rullst/Rullst/commit/af067124c5199fdb93ce51b5be55f71c66cfb707"
        },
        "date": 1798858632222,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1183083,
            "range": "± 8763",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 41248,
            "range": "± 868",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2760,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2926,
            "range": "± 136",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1223,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 796641,
            "range": "± 6163",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 876492,
            "range": "± 5695",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1718446,
            "range": "± 16887",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5130502,
            "range": "± 30081",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8222186,
            "range": "± 115934",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9007441,
            "range": "± 425089",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 18132458,
            "range": "± 137683",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 55673771,
            "range": "± 582082",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 18833068,
            "range": "± 425457",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 57420249,
            "range": "± 728500",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 38847259,
            "range": "± 378422",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 241994157,
            "range": "± 3471626",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 71634066,
            "range": "± 801452",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 215693797,
            "range": "± 1844140",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 113,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 100,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 107,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 77,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1668,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1537,
            "range": "± 99",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1812,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 551,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3127,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2513,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 619,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3320,
            "range": "± 69",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2815,
            "range": "± 52",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 641,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3447,
            "range": "± 54",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2946,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 736,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3556,
            "range": "± 70",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3019,
            "range": "± 82",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1067,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5338,
            "range": "± 315",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4942,
            "range": "± 68",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1294,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7163,
            "range": "± 381",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 6985,
            "range": "± 99",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "9406f4cf4adab8ebff231e1f92b6076bb2749a13",
          "message": "fix(cli): removed billing prices, parked migrations and other 13.1.1 fixes (#1187)\n\n* fix(cli): keep parked migrations out, name an outdated CLI, skip redirects in the PWA cache\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r\n\n* fix(core): serve the smaller compressed variant of a static file\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r\n\n* fix(cli): reconcile removed billing prices and link only exact addresses\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r\n\n---------\n\nCo-authored-by: Claude <noreply@anthropic.com>",
          "timestamp": "2027-01-02T03:33:57Z",
          "tree_id": "a1ed0caae72f287862052eb6d7159f6359411c40",
          "url": "https://github.com/Rullst/Rullst/commit/9406f4cf4adab8ebff231e1f92b6076bb2749a13"
        },
        "date": 1798861597859,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 997276,
            "range": "± 6051",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 31234,
            "range": "± 475",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2053,
            "range": "± 225",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2190,
            "range": "± 70",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 965,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 509353,
            "range": "± 18478",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 547989,
            "range": "± 13640",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1089470,
            "range": "± 39799",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 3465209,
            "range": "± 48174",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 5337783,
            "range": "± 104246",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 5618257,
            "range": "± 72133",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 11091820,
            "range": "± 434765",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 35005689,
            "range": "± 658427",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 12716855,
            "range": "± 435752",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 40391645,
            "range": "± 813240",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 21016176,
            "range": "± 426095",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 147174276,
            "range": "± 1733656",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 48136970,
            "range": "± 578672",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 148814750,
            "range": "± 3482603",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 94,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 78,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 33,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 83,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 64,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1364,
            "range": "± 78",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1206,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1444,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 465,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2357,
            "range": "± 53",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 1957,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 531,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2515,
            "range": "± 224",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2078,
            "range": "± 149",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 545,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2624,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2244,
            "range": "± 65",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 593,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 2704,
            "range": "± 133",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2297,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 868,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 3912,
            "range": "± 80",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 3539,
            "range": "± 137",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1092,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 5238,
            "range": "± 192",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 5129,
            "range": "± 326",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "20dac38905bab5e2ced38c6fdc98e30a67850cde",
          "message": "fix(capital): wrap wide invoice text before the page edge (#1188)\n\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r\n\nCo-authored-by: Claude <noreply@anthropic.com>",
          "timestamp": "2027-01-02T04:11:58Z",
          "tree_id": "8897d8a1b998ad3f31fe2b707bccdabe9f48917b",
          "url": "https://github.com/Rullst/Rullst/commit/20dac38905bab5e2ced38c6fdc98e30a67850cde"
        },
        "date": 1798863726939,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145144,
            "range": "± 1398",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30434,
            "range": "± 239",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2847,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3026,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1357,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 646551,
            "range": "± 3022",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 704592,
            "range": "± 2607",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1700866,
            "range": "± 7434",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5429621,
            "range": "± 14422",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 6825263,
            "range": "± 32980",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 7332069,
            "range": "± 30900",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 17987497,
            "range": "± 58877",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 57631075,
            "range": "± 134968",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 18869702,
            "range": "± 16710",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 59502633,
            "range": "± 1123680",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 35104376,
            "range": "± 59125",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 226946715,
            "range": "± 691529",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 73070684,
            "range": "± 310292",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 229273394,
            "range": "± 1030394",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 109,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 100,
            "range": "± 2",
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
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1827,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1685,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1992,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 616,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3331,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2749,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 699,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3500,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3001,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 748,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3724,
            "range": "± 52",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3141,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 817,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3718,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3209,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1218,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 5691,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5289,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1504,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 7521,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 7201,
            "range": "± 107",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "e09fe6a11f7b7b22e007fa8f06284a6b052c473f",
          "message": "build(toolchain): move the stable pin to Rust 1.101.0 (#1189)\n\n* build(toolchain): move the stable pin to Rust 1.101.0\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r\n\n* test(orm): expect the extra context line of Rust 1.101\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r\n\n* refactor(studio): drop a redundant zero check in the history error rate\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r\n\n---------\n\nCo-authored-by: Claude <noreply@anthropic.com>",
          "timestamp": "2027-01-02T06:07:20Z",
          "tree_id": "3457214d14dca67b060adf782eab3019807651ab",
          "url": "https://github.com/Rullst/Rullst/commit/e09fe6a11f7b7b22e007fa8f06284a6b052c473f"
        },
        "date": 1798870726448,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306461,
            "range": "± 23529",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 37667,
            "range": "± 539",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3654,
            "range": "± 259",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3829,
            "range": "± 46",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1622,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 924538,
            "range": "± 7803",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 1000150,
            "range": "± 2985",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2386360,
            "range": "± 6705",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6947626,
            "range": "± 20265",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9629583,
            "range": "± 64706",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 10499754,
            "range": "± 255135",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 25098882,
            "range": "± 90684",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 73761347,
            "range": "± 194884",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25520192,
            "range": "± 35332",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 77866794,
            "range": "± 271856",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 44202049,
            "range": "± 75868",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 278126039,
            "range": "± 582919",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 99999341,
            "range": "± 1086908",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 292004909,
            "range": "± 1732850",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 122,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 128,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 44,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 113,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 102,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2175,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1952,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2386,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 752,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4087,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3299,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 840,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4403,
            "range": "± 54",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3584,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 909,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4634,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3826,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 955,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4695,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3900,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1493,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7021,
            "range": "± 60",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6399,
            "range": "± 54",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1813,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 9843,
            "range": "± 97",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9457,
            "range": "± 36",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "165d26e68d85f5777ea403c3479aa7443a7d0f32",
          "message": "fix(cli): keep a removed price with a full allowlist and complete the 13.1.1 notes (#1191)\n\n* fix(cli): keep a removed price with a full allowlist and complete the 13.1.1 notes\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r\n\n* test(cli): verify a prepared project with an empty Cargo cache\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r\n\n---------\n\nCo-authored-by: Claude <noreply@anthropic.com>",
          "timestamp": "2027-01-02T07:17:22Z",
          "tree_id": "139ac67be50b9e205329d1ce84eec4c3689c1bd0",
          "url": "https://github.com/Rullst/Rullst/commit/165d26e68d85f5777ea403c3479aa7443a7d0f32"
        },
        "date": 1798874804967,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 929862,
            "range": "± 19583",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 24481,
            "range": "± 75",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 1963,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 2088,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 913,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 512660,
            "range": "± 1243",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 560656,
            "range": "± 8129",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1118855,
            "range": "± 5568",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 3322619,
            "range": "± 35823",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 5356466,
            "range": "± 14142",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 5859198,
            "range": "± 187353",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 11613283,
            "range": "± 69406",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 35679076,
            "range": "± 884635",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 12528204,
            "range": "± 98921",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 37831033,
            "range": "± 120698",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 21583111,
            "range": "± 172191",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 146161953,
            "range": "± 1224602",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 46585948,
            "range": "± 922145",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 142699249,
            "range": "± 1059934",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 93,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 74,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 31,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 78,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 62,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1293,
            "range": "± 48",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1110,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1371,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 417,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2319,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 1905,
            "range": "± 120",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 464,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 2427,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2000,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 489,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2501,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2117,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 552,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 2591,
            "range": "± 89",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2197,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 808,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 3730,
            "range": "± 359",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 3400,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1015,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 5032,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 4794,
            "range": "± 23",
            "unit": "ns/iter"
          }
        ]
      },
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
          "id": "a96b1a544ca9a0ae4ee3b6a2348ec75800fd4aec",
          "message": "chore(release): prepare 13.1.1 (#1192)\n\nVersions, pins, lock files, changelog and documentation of patch release 13.1.1.\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01EL2eyaannirL4xDnLByP5r",
          "timestamp": "2027-01-02T12:34:05Z",
          "tree_id": "be1872a9d703366d727727df30facf66cd2ba1bc",
          "url": "https://github.com/Rullst/Rullst/commit/a96b1a544ca9a0ae4ee3b6a2348ec75800fd4aec"
        },
        "date": 1798894560860,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1306757,
            "range": "± 3708",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 37688,
            "range": "± 823",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3674,
            "range": "± 193",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3869,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1591,
            "range": "± 102",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 916425,
            "range": "± 4542",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 996211,
            "range": "± 6783",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2231724,
            "range": "± 9085",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 7055814,
            "range": "± 10988",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9607215,
            "range": "± 128513",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 11143294,
            "range": "± 118145",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23526021,
            "range": "± 94582",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 74433363,
            "range": "± 303724",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 24586186,
            "range": "± 66563",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 76910895,
            "range": "± 269493",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.0",
            "value": 41715888,
            "range": "± 881378",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_worst/13.1",
            "value": 272217810,
            "range": "± 877476",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 94142795,
            "range": "± 736887",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 288325021,
            "range": "± 1488252",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 121,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 127,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 43,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 112,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 100,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 2152,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1975,
            "range": "± 74",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2452,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 734,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 4099,
            "range": "± 51",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 3285,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 818,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 4277,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3616,
            "range": "± 47",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 892,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 4527,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3867,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 995,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 4618,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3904,
            "range": "± 46",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1503,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 7119,
            "range": "± 67",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 6464,
            "range": "± 381",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1849,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 9531,
            "range": "± 109",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 9470,
            "range": "± 68",
            "unit": "ns/iter"
          }
        ]
      }
    ]
  }
}