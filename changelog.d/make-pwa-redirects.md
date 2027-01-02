### Fixed

- **`make:pwa`:** the service worker no longer stores the response of a followed
  redirect under the address that was asked for, for example the sign-in page as
  the offline page. A service worker generated earlier is the application's file
  and does not change: add `if (response.redirected) return false;` to
  `storable` in `src/pwa/sw.js`, and raise the version of the package, which
  makes browsers discard the pages stored before.
