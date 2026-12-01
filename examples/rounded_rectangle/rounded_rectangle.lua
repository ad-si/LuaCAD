function rounded_rect(width, height, radius)
  local model =
    circle({ r = radius }):translate(radius, radius)
    + circle({ r = radius }):translate(width - radius, radius)
    + circle({ r = radius }):translate(radius, height - radius)
    + circle({ r = radius }):translate(width - radius, height - radius)
  return model:hull()
end

render(
  rounded_rect(20, 10, 2)
    :linear_extrude(5)
)
