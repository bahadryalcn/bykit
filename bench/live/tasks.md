# bykit live trial: tasks

Work inside the copied project directory. Touch only the listed files. Keep each file's
existing line endings. Make no other changes (no reformatting, no extra edits).

1. `src/Header.tsx`: the Menu button toggles `open` using the current value. Change it to
   the functional form of the state setter, so it reads the previous value as `v` and sets
   `!v` (`setOpen((v) => !v)`).

2. `src/Panel.tsx`: the import list from `../shared/icons` has unused specifiers. Remove
   `type ReactNode`, `LoaderCircle` and `X` from it. Keep `useEffect` and `Check`.
   (Leave the rest of the file alone, even though `ReactNode` is still used below.)

3. `src/store.ts`: rewrite `loadSettings` so bad JSON no longer throws.
   - Parse inside try/catch; on failure use an empty object. Type the variable
     `Record<string, unknown>`.
   - `theme` logic unchanged.
   - `density` is `parsed.density` only if it is a string, else `"normal"`.
   - Move the font size clamp into a new helper `clampFont(n: number): number` placed right
     after `loadSettings`: NaN gives 14, otherwise clamp to the range 10 to 24.
   - `loadSettings` calls `clampFont(Number(parsed.fontSize))` and returns
     `{ theme, density, fontSize }`.

4. `src/Rows.tsx`: rename the identifier `itemList` to `entries` everywhere in the file
   (prop, type annotation and all usages).

5. Two files:
   - `src/types.ts`: add a required `email: string` field to `User`, right after `name`.
   - `src/api.ts`: the "request failed" error should include the HTTP status. Make the
     message the template literal `` `request failed: ${res.status}` ``.

6. `src/legacy.ts` (CRLF file, keep CRLF):
   - In `LIMITS`, change `retries` to 5 and `timeoutMs` to 8000.
   - In `describe`, replace the string concatenation with a template literal:
     `` `attempt ${attempt}` ``.

7. `src/strings.ts`:
   - `multi` gets a third line: its value must become `"line one\nline two\nline three"`
     (the `\n` stays as an escape sequence in source, not a real newline).
   - `accent` becomes `"café — naïve → ok"` (note the `→` character).

8. `src/math.test.ts`: append a new `describe("add negatives", ...)` block at the end of the
   file, after a blank line, containing one test `it("adds", ...)` that expects
   `add(-1, -2)` to be `-3`. Same style as the existing block:
   ```ts
   describe("add negatives", () => {
     it("adds", () => {
       expect(add(-1, -2)).toBe(-3);
     });
   });
   ```
