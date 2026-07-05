local message = "The quick brown fox "
  .. subject
  .. " jumps over the lazy "
  .. object
  .. " and then "
  .. rest
local allowed = firstCondition == otherValue + 1 and secondCondition ~= nil
  or thirdCondition and fourthCondition
if
  (
    firstCondition == otherValue + 1
    and secondCondition ~= nil
    and (thirdCondition or fourthCondition)
  )
then
  print(1)
end
local choice = if condition
  then someValueThatIsLong(1)
  elseif other then anotherLongValue(2)
  else theFinalValue(3, 4)
