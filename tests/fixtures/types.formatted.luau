--!strict
export type Map<K, V> = { [K]: V }
type Maybe<T> = T? | false
local function identity<T>(value: T): T
  return value
end
local count: number = identity(3)
local values: { [string]: number } = { first = count, second = 4 }
local function forward(...: number): (number, ...number)
  return 1, ...
end
local callback: ((number) -> number)? = nil
return values, forward, callback
