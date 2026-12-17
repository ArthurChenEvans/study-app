Feature: Memory palaces and number systems
  Your own mnemonic systems and memory palaces, kept as notes to look at. Nothing is scheduled.

  # R230
  Scenario: Keeping a number system
    When I add a system called "Anime digits" with keys 0–9 as person, action and object
    And I fill in 1 as Ichigo, cutting a strawberry
    Then the system lists keys 0 to 9 with Ichigo against 1
    And it is still there after a sync or a restore

  # R230
  Scenario: Bigger systems
    When I add a system with keys 000–999
    Then its keys show a hundred at a time

  # R230
  Scenario: A key must fit its system
    When a key has the wrong number of digits or is in the system twice
    Then it isn't kept

  # R230
  Scenario: Trying a number
    Given 1 is Ichigo, 2's action is bouncing on clouds and 6's object is fire
    When I try 126
    Then it reads Ichigo, bouncing on clouds, fire

  # R230
  Scenario: Palaces, rooms and loci
    When I add a palace called "Home" with a room called "Bedroom"
    And I add the loci Door and Bed in that order
    Then Bedroom lists Door then Bed, and every fifth locus is marked as a landmark

  # R230
  Scenario: A grid room
    When I add a room with the grid layout
    Then it starts with 54 loci, 9 on the floor, each wall and the ceiling

  # R230
  Scenario: Walking a room
    When I open Bedroom
    Then each locus's scene is hidden
    When I press Reveal next
    Then only the first scene shows
    When I press Reveal all
    Then every scene shows
