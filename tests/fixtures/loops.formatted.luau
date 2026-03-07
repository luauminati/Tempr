local total = 0
for index = 1, 8, 2 do
  if index == 3 then
    continue
  end
  total += index
end
for key, value in pairs({ 1, 2, 3 }) do
  total += key + value
end
repeat
  local delta = 1
  total -= delta
until total < 1
do
  local result = if total == 0
    then "zero"
    elseif total > 0 then "positive"
    else "negative"
  print(result)
end
return total
