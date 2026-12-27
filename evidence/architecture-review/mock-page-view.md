# Sketch of the proposed page view on the probe pages

Output of `probes/mock-page-view.mjs`: a throwaway renderer, not product code.

````text
### booking
Room booking  http://site/booking
# Book a meeting room
Today is Tuesday 9 March 2027.
Rooms on floor 3 are closed for painting until Friday. Use floor 5 instead.
Hourly rate
18 credits
Longest booking
2 hours
[1] combobox "Room" = 3A (3A / 5C)
[2] date "Date"
Dates use the depot calendar, week starts Sunday.
[3] button "Book"

### dashboard
Depot overview  http://site/dashboard
# Overview
Open orders
1,284
up 4% on last week
Late deliveries
37
target is under 25
Stock value
$92,410
as of 06:00
Last import failed at 05:42. Figures may be a day old.
[1] link "Late orders" -> /orders?status=late&page=2

### table
Invoices  http://site/table
# Invoices
No. | Client | Due | Amount | State
INV-700 | Client A0 | 2027-01-10 | 45.50 | paid | [1] button "Remind"
INV-701 | Client H1 | 2027-02-11 | 182.50 | open | [2] button "Remind"
INV-702 | Client O2 | 2027-03-12 | 319.50 | overdue | [3] button "Remind"
INV-703 | Client V3 | 2027-04-13 | 456.50 | paid | [4] button "Remind"
INV-704 | Client C4 | 2027-05-14 | 593.50 | open | [5] button "Remind"
INV-705 | Client J5 | 2027-06-15 | 730.50 | overdue | [6] button "Remind"
INV-706 | Client Q6 | 2027-07-16 | 867.50 | paid | [7] button "Remind"
INV-707 | Client X7 | 2027-08-17 | 104.50 | open | [8] button "Remind"
INV-708 | Client E8 | 2027-01-18 | 241.50 | overdue | [9] button "Remind"
INV-709 | Client L9 | 2027-02-10 | 378.50 | paid | [10] button "Remind"
INV-710 | Client S10 | 2027-03-11 | 515.50 | open | [11] button "Remind"
INV-711 | Client Z11 | 2027-04-12 | 652.50 | overdue | [12] button "Remind"
INV-712 | Client G12 | 2027-05-13 | 789.50 | paid | [13] button "Remind"
INV-713 | Client N13 | 2027-06-14 | 26.50 | open | [14] button "Remind"
INV-714 | Client U14 | 2027-07-15 | 163.50 | overdue | [15] button "Remind"
INV-715 | Client B15 | 2027-08-16 | 300.50 | paid | [16] button "Remind"
INV-716 | Client I16 | 2027-01-17 | 437.50 | open | [17] button "Remind"
INV-717 | Client P17 | 2027-02-18 | 574.50 | overdue | [18] button "Remind"
INV-718 | Client W18 | 2027-03-10 | 711.50 | paid | [19] button "Remind"
INV-719 | Client D19 | 2027-04-11 | 848.50 | open | [20] button "Remind"
INV-720 | Client K20 | 2027-05-12 | 85.50 | overdue | [21] button "Remind"
INV-721 | Client R21 | 2027-06-13 | 222.50 | paid | [22] button "Remind"
INV-722 | Client Y22 | 2027-07-14 | 359.50 | open | [23] button "Remind"
INV-723 | Client F23 | 2027-08-15 | 496.50 | overdue | [24] button "Remind"

### plainTable
Rates  http://site/plainTable
# Rates
Zone | Price
Harbour | 41.20
Airfield | 67.90

### article
Depot handbook  http://site/article
# Depot handbook
## Part 1
Section 1 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 2
Section 2 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 3
Section 3 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 4
Section 4 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 5
Section 5 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 6
Section 6 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 7
Section 7 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 8
Section 8 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 9
Section 9 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 10
Section 10 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 11
Section 11 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 12
Section 12 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 13
Section 13 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 14
Section 14 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 15
Section 15 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 16
Section 16 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 17
Section 17 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 18
Section 18 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 19
Section 19 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 20
Section 20 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 21
Section 21 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 22
Section 22 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter. The replacement badge fee is 14 credits, paid at counter 6.
## Part 23
Section 23 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 24
Section 24 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 25
Section 25 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 26
Section 26 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 27
Section 27 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 28
Section 28 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 29
Section 29 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
## Part 30
Section 30 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
Questions:
[1] link "contact the desk" -> /contact?topic=handbook

### widgets
Choose a plan  http://site/widgets
# Choose a plan
[1] clickable "Basic 3 seats, 9 a month"
[2] clickable "Team 12 seats, 29 a month"
Region:
[3] clickable "Select region"
[4] clickable "⚙"

### inlineError
New supplier  http://site/inlineError
# New supplier
[1] textbox "Name" = Aldgate Paper
[2] textbox "Tax code" = 77-1
[3] button "Save supplier"

### inlineResult
Parcel label  http://site/inlineResult
# Parcel label
Weight 2.4 kg to Leith.
[1] button "Create label"

### toast
Preferences  http://site/toast
# Preferences
[1] checkbox "Weekly digest"
[2] button "Save preferences"

### newPage
Orders  http://site/newPage
# Orders
3 orders wait for approval.
[1] link "Review order 5521" -> /newPage2

### frame
Payment  http://site/frame
# Payment
[1] button "Pay 41.20"
Charged in EUR.
Cards from region B are refused.
[2] textbox "Holder"
````
