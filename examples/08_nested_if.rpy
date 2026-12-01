def check_score(score):
    if score >= 90:
        return 1
    else:
        if score >= 70:
            return 2
        else:
            return 3

return check_score(85)
