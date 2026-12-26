









extern fn malloc(size: usize) -> *mut void;
extern fn free(ptr: *mut void) -> void;
extern fn realloc(ptr: *mut void, size: usize) -> *mut void;

extern fn cp_bounds_fail(index: usize, length: usize);

struct Vec[T] {
    data: *mut T,
    length: usize,
    capacity: usize,
}

impl Vec[T] {
    fn new() -> Vec[T] {
        return Vec[T] { data: null, length: 0, capacity: 0 };
    }

    fn with_capacity(cap: usize) -> Vec[T] {
        let mut v: Vec[T] = Vec::new();
        v.reserve(cap);
        return v;
    }

    fn len(&self) -> usize {
        return self.length;
    }

    fn capacity(&self) -> usize {
        return self.capacity;
    }

    fn is_empty(&self) -> bool {
        return self.length == 0;
    }

    fn get(&self, i: usize) -> T {
        if i >= self.length {
            cp_bounds_fail(i, self.length);
        }
        return self.data[i];
    }

    fn set(&mut self, i: usize, value: T) {
        if i >= self.length {
            cp_bounds_fail(i, self.length);
        }
        self.data[i] = value;
    }

    fn push(&mut self, value: T) {
        if self.length == self.capacity {
            self.grow(self.capacity * 2 + 4);
        }
        self.data[self.length] = value;
        self.length = self.length + 1;
    }

    fn pop(&mut self) -> T {
        if self.length > 0 {
            self.length = self.length - 1;
            return self.data[self.length];
        }
        cp_bounds_fail(0, 0);
        return self.data[0];
    }

    fn insert(&mut self, i: usize, value: T) {
        if self.length == self.capacity {
            self.grow(self.capacity * 2 + 4);
        }
        let mut at: usize = i;
        if at > self.length {
            at = self.length;
        }
        let mut j: usize = self.length;
        while j > at {
            self.data[j] = self.data[j - 1];
            j = j - 1;
        }
        self.data[at] = value;
        self.length = self.length + 1;
    }

    fn remove(&mut self, i: usize) -> T {
        if i >= self.length {
            cp_bounds_fail(i, self.length);
        }
        let out = self.data[i];
        let mut j: usize = i;
        while j + 1 < self.length {
            self.data[j] = self.data[j + 1];
            j = j + 1;
        }
        if self.length > 0 {
            self.length = self.length - 1;
        }
        return out;
    }

    fn last(&self) -> T {
        if self.length == 0 {
            cp_bounds_fail(0, 0);
        }
        return self.data[self.length - 1];
    }

    fn reserve(&mut self, extra: usize) {
        let required = self.length + extra;
        if required > self.capacity {
            let mut new_cap = required;
            if self.capacity * 2 > new_cap {
                new_cap = self.capacity * 2;
            }
            self.grow(new_cap);
        }
    }

    fn grow(&mut self, new_cap: usize) {
        let bytes: usize = sizeOf[T] * new_cap;
        if self.data == null {
            self.data = malloc(bytes) as *mut T;
        } else {
            self.data = realloc(self.data as *mut void, bytes) as *mut T;
        }
        self.capacity = new_cap;
    }

    fn truncate(&mut self, n: usize) {
        if n < self.length {
            self.length = n;
        }
    }

    fn clear(&mut self) {
        self.length = 0;
    }

    fn free_buf(&self) {
        free(self.data as *mut void);
    }
}