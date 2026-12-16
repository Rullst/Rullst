### Fixed

- `rullst-mail`: native AWS SES sends (`MAIL_DRIVER=ses` with AWS keys,
  `AwsSesDriver::try_native` and `try_native_with_provider`) had no request
  deadline, so a connection that was accepted but never answered kept
  `Mail::send` or a queue job waiting until the kernel or `job_timeout` gave
  up, and the AWS SDK resent a `SendEmail` after a timeout, a 5xx or a 429,
  which can deliver a message twice. They now have a five-second connection
  deadline and a 30-second deadline for the whole send, the values of the
  REST transports, and are made once; the error goes to the caller or the
  queue's retry. A config passed to `AwsSesDriver::from_native_config` keeps
  the timeouts it sets and gets these for the ones it leaves unset; its retry
  policy, including the standard one `aws_config::load_defaults` sets, is
  replaced by a single attempt, so a throttled or failed send that the SDK
  retried in 13.0 now returns its error.
