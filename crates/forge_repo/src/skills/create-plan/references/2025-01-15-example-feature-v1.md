# Add a Limit for Failed Logins

## Objective

Block an account for 15 minutes after five failed logins, so that passwords cannot be guessed by trying many of them. Users who log in correctly notice no difference.

## Out of Scope

- Attempts spread over many accounts: they need a limit by network address, which is a separate change

## Status

- Done: nothing yet
- Next: task 1
- Open questions: should an administrator be able to unblock an account?

## Implementation Plan

- [ ] 1. Store the number of failed logins and the time of the last one with the account (`src/accounts/model.py:18`)
  - Needs a database migration with zero as the value for existing accounts
  - Reason: the limit has to work across several servers, so it cannot live in memory
- [ ] 2. Count failures and reset the count after a correct login (`src/accounts/login.py:42`)
  - Depends on task 1
  - Reason: this is the only place where passwords are compared
- [ ] 3. Reject logins for a blocked account with the same message as for a wrong password (`src/accounts/login.py:57`)
  - Depends on task 2
  - Reason: a different message would reveal which accounts exist
- [ ] 4. Cover the limit, the reset and the end of the block with tests (`tests/test_login.py`)
  - Depends on task 3
- [ ] 5. Describe the limit in `docs/login.md`

## Verification Criteria

- The sixth login within 15 minutes after five failures is rejected, even with the correct password
- A correct login after four failures resets the count
- The account works again 15 minutes after the last failure
- All existing login tests pass unchanged

## Decisions

- The block ends by itself. A block that only an administrator can lift would let anyone lock other users out for good.

## Potential Risks and Mitigations

1. **Someone blocks another user on purpose**
   Mitigation: keep the block short and record the address of each failed login
2. **The migration locks a large table**
   Mitigation: add the columns with a default value that needs no rewrite of the table

## Alternative Approaches

1. Limit by network address: does not affect the account owner, but fails when the attempts come from many addresses
2. Show a CAPTCHA after three failures: stops scripts, but adds an outside service and is hard to use for some people
