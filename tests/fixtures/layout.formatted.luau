local record = { answer = 42, nested = { 1, 2, 3 } }
local function callback(a, b, ...)
  if a then
    return b, ...
  else
    return nil
  end
end
function record:method(value)
  self.answer += value
  return self.answer
end
while true do
  callback(record.answer)
  break
end
return callback(record:method(7), { record.answer })
