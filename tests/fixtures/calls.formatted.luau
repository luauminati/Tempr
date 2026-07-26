local Players = game:GetService("Players")

part.Touched:Connect(function(hit)
  print(hit)
end)
task.delay(5, function() end)
pcall(function()
  error("x")
end, 1, 2)
create("Frame", {
  Size = UDim2.new(1, 0, 1, 0),
  Position = UDim2.new(0, 0, 0, 0),
  Name = "Frame",
  Visible = true,
})
emit(build("adrp", { register, symbol }, {
  defines = { register },
  uses = { register, anotherRegister },
}))
assert((function()
  return 5
end)() == 5)
local promise = Promise.new(resolve)
  :andThen(function(value)
    return value
  end)
  :catch(function(err)
    warn(err)
  end)
  :finally(cleanup)
local sum = someModule.someFunction(
  argumentNumberOne,
  argumentNumberTwo,
  argumentThree,
  four,
  five
)
local moved =
  someModule.someFunction(argumentNumberOne, argumentNumberTwo, argument)
load([[return 1]])
configure({ retries = 3 })
foo( -- why
  first, -- the first
  second
)
