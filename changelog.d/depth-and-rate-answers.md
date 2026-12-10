Fixed:

- `:ACQuire:MDEPth?` and `:ACQuire:SRATe?` answer the record the scope takes: Auto at 200 us/div answered 500000
  points at 250 MSa/s, the stock system's estimate, for records of 100000 points at 31.25 MSa/s, and a 1 M record
  250 MSa/s for 312.5. `:ACQuire:MDEPth 500k`, no depth of the Acquire menu, was taken as Auto and recorded 100000
  points; it is refused with the depths the scope takes (unit).
