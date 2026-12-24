## ADDED Requirements

### Requirement: Parent genres in the Genre filter
The Genre filter's list SHALL group the library's genres under their parent genre from the genre table, with each parent's track count, and picking a parent SHALL add the search term `family:=<parent>`, which matches the tracks of every genre under it when the search runs. A genre the table doesn't know SHALL be listed on its own.

#### Scenario: Pick a parent
- **WHEN** the library has 120 "Deep House" and 80 "Tech House" tracks and the DJ picks House
- **THEN** the list shows all 200, with any tracks whose genre is "House" itself

#### Scenario: A saved smart list
- **WHEN** a smart list holds `family:=House` and a track tagged "Jackin House" is added to the library
- **THEN** the list shows it without being edited
