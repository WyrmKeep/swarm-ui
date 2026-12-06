from datetime import date


def add_months(day, months):
    month = (day.month + months) % 12
    year = day.year + (day.month + months) // 12
    return date(year, month, day.day)


def age_in_years(born, today):
    return today.year - born.year
