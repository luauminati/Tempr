local function collect(
  firstParameterWithALongName,
  secondParameterWithALongName,
  thirdParameterWithALongName
)
  return firstParameterWithALongName
    + secondParameterWithALongName
    + thirdParameterWithALongName
end
consume(
  function(value)
    return value
  end
)
return choose(
  1,
  function(
    firstParameterWithALongName,
    secondParameterWithALongName,
    thirdParameterWithALongName
  )
    local result, unused =
      collect(
        firstParameterWithALongName,
        secondParameterWithALongName,
        thirdParameterWithALongName
      ),
      nil
    return result, unused
  end
)
