module example.test/main
go 1.23
require (
 example.test/old v1.0.0
 example.test/local v1.2.0
)
replace example.test/local => ./local
replace example.test/old => example.test/fork v1.1.0-20240506070809-123456789abc
exclude example.test/old v1.0.1
