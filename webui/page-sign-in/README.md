# fgbudget-webui-page-sign-in

What stands in for the app while there is no session.

- `SignInGate`: the name and a single "Sign in" button. It asks the backend where OpenID
  sign-in starts and sends the browser there; the server brings it back signed in.
- After a sign-out, or a session the server ended, the gate says "You are signed out."
- `FirstBudget`: signed in with no budget to open; a name makes the first one.
- `Checking`: the moment before the server has said who is signed in.
- `Unreachable`: the server did not answer, with a way to ask again.
