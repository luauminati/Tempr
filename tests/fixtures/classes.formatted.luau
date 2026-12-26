export open class Point extends Shapes.Base -- header
  public x: number
  public y
  -- note
  public state: { [number]: string } -- why

  function __init(self, x)
    self.x = x
  end
  public function get<T>(self, value: T): T?
    return value
  end
  -- last
end
class Empty end
class Child extends Point end
class Commented
  -- nothing
end
class Wide
  public property: { first: string, second: number, third: boolean, fourth: T }
  function method(
    self,
    first: string,
    second: number,
    third: boolean,
    fourth: T
  ) end
end
local class = class.isinstance(Empty, Child)
