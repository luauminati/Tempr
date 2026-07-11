local options = {
  first = 1,
  second = 2, -- trailing explanation
  third = 3, -- another explanation
  fourth = function(value)
    return value
  end, -- callable explanation
}
return choose(
  options,
  {
    ["<="] = { 3, 3 },
    [">="] = { 3, 3 }, -- comparisons
    ["and"] = { 2, 2 }, -- conjunction
  }
)
