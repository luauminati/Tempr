type State =
  | "idle"
  | "running"
  | "completed"
  | "failed"
  | "cancelled"
  | "waiting for something"
type Object = {
  name: string,
  [number]: boolean,
  read items: { number },
  callback: (a: number, ...string) -> (),
}
local function longFunctionName(
  argument,
  second: number?,
  ...: string
): (boolean, string)
  return true, "x"
end
