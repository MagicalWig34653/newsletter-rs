# Contributing

Bug reports and ideas are welcome. Please use the issue templates, write in English or German, and use made-up data only:
no real addresses, server names or screenshots with personal data.

Security problems do not belong in an issue, see [SECURITY.md](SECURITY.md).

## Working on the code

You need Rust, Node 24, Docker, PHP 8.2 or newer, Bash 4.4 or newer and `shellcheck`.

```sh
make test   # checks, unit tests, tests against a real MariaDB
make e2e    # the whole program with database, test mailbox (Mailpit) and browser
```

- For anything bigger than a small fix, open an issue first.
- Write the test first and see it fail. Every function has an end-to-end test.
- Code, identifiers, comments and logs are English; texts people read in the interface and in mails are German.
- Never send test mails to real addresses; use Mailpit and `example.test`.

## License of contributions

By opening a pull request you agree that your contribution is licensed like the part you change: AGPL-3.0-or-later,
or MIT for the PHP library in `sdk/php`.
