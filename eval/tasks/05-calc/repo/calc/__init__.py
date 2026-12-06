class CalcError(Exception):
    def __init__(self, message, position):
        super().__init__(message)
        self.message = message
        self.position = position


def evaluate(source):
    raise NotImplementedError
