#include "eden/fs/store/ObjectFetchContext.h"
#include "eden/fs/model/TreeEntry.h"
#include "eden/fs/config/HgObjectIdFormat.h"
#include "eden/scm/lib/backingstore/include/SaplingBackingStoreError.h"
#include "eden/scm/lib/backingstore/include/ffi.h"
#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <exception>
#include <initializer_list>
#include <iterator>
#include <memory>
#include <new>
#include <stdexcept>
#include <string>
#include <type_traits>
#include <utility>
#if __cplusplus >= 201703L
#include <string_view>
#endif
#if __cplusplus >= 202002L
#include <ranges>
#endif

#ifdef __GNUC__
#pragma GCC diagnostic ignored "-Wmismatched-new-delete"
#pragma GCC diagnostic ignored "-Wmissing-declarations"
#pragma GCC diagnostic ignored "-Wshadow"
#ifdef __clang__
#pragma clang diagnostic ignored "-Wdollar-in-identifier-extension"
#endif // __clang__
#endif // __GNUC__

namespace rust {
inline namespace cxxbridge1 {
// #include "rust/cxx.h"

#ifndef CXXBRIDGE1_PANIC
#define CXXBRIDGE1_PANIC
template <typename Exception>
void panic [[noreturn]] (const char *msg);
#endif // CXXBRIDGE1_PANIC

struct unsafe_bitcopy_t;

namespace {
template <typename T>
class impl;
} // namespace

template <typename T>
::std::size_t size_of();
template <typename T>
::std::size_t align_of();

#ifndef CXXBRIDGE1_RUST_STRING
#define CXXBRIDGE1_RUST_STRING
class String final {
public:
  String() noexcept;
  String(const String &) noexcept;
  String(String &&) noexcept;
  ~String() noexcept;

  String(const std::string &);
  String(const char *);
  String(const char *, std::size_t);
  String(const char16_t *);
  String(const char16_t *, std::size_t);
#ifdef __cpp_char8_t
  String(const char8_t *s);
  String(const char8_t *s, std::size_t len);
#endif

  static String lossy(const std::string &) noexcept;
  static String lossy(const char *) noexcept;
  static String lossy(const char *, std::size_t) noexcept;
  static String lossy(const char16_t *) noexcept;
  static String lossy(const char16_t *, std::size_t) noexcept;

  String &operator=(const String &) & noexcept;
  String &operator=(String &&) & noexcept;

  explicit operator std::string() const;

  const char *data() const noexcept;
  std::size_t size() const noexcept;
  std::size_t length() const noexcept;
  bool empty() const noexcept;

  const char *c_str() noexcept;

  std::size_t capacity() const noexcept;
  void reserve(size_t new_cap) noexcept;

  using iterator = char *;
  iterator begin() noexcept;
  iterator end() noexcept;

  using const_iterator = const char *;
  const_iterator begin() const noexcept;
  const_iterator end() const noexcept;
  const_iterator cbegin() const noexcept;
  const_iterator cend() const noexcept;

  bool operator==(const String &) const noexcept;
  bool operator!=(const String &) const noexcept;
  bool operator<(const String &) const noexcept;
  bool operator<=(const String &) const noexcept;
  bool operator>(const String &) const noexcept;
  bool operator>=(const String &) const noexcept;

  void swap(String &) noexcept;

  String(unsafe_bitcopy_t, const String &) noexcept;

private:
  struct lossy_t;
  String(lossy_t, const char *, std::size_t) noexcept;
  String(lossy_t, const char16_t *, std::size_t) noexcept;
  friend void swap(String &lhs, String &rhs) noexcept { lhs.swap(rhs); }

  std::array<std::uintptr_t, 3> repr;
};
#endif // CXXBRIDGE1_RUST_STRING

#ifndef CXXBRIDGE1_RUST_STR
#define CXXBRIDGE1_RUST_STR
class Str final {
public:
  Str() noexcept;
  Str(const String &) noexcept;
  Str(const std::string &);
  Str(const char *);
  Str(const char *, std::size_t);

  Str &operator=(const Str &) & noexcept = default;

  explicit operator std::string() const;
#if __cplusplus >= 201703L
  explicit operator std::string_view() const;
#endif

  const char *data() const noexcept;
  std::size_t size() const noexcept;
  std::size_t length() const noexcept;
  bool empty() const noexcept;

  Str(const Str &) noexcept = default;
  ~Str() noexcept = default;

  using iterator = const char *;
  using const_iterator = const char *;
  const_iterator begin() const noexcept;
  const_iterator end() const noexcept;
  const_iterator cbegin() const noexcept;
  const_iterator cend() const noexcept;

  bool operator==(const Str &) const noexcept;
  bool operator!=(const Str &) const noexcept;
  bool operator<(const Str &) const noexcept;
  bool operator<=(const Str &) const noexcept;
  bool operator>(const Str &) const noexcept;
  bool operator>=(const Str &) const noexcept;

  void swap(Str &) noexcept;

private:
  class uninit;
  Str(uninit) noexcept;
  friend impl<Str>;

  std::array<std::uintptr_t, 2> repr;
};
#endif // CXXBRIDGE1_RUST_STR

#ifndef CXXBRIDGE1_RUST_SLICE
#define CXXBRIDGE1_RUST_SLICE
namespace detail {
template <bool>
struct copy_assignable_if {};

template <>
struct copy_assignable_if<false> {
  copy_assignable_if() noexcept = default;
  copy_assignable_if(const copy_assignable_if &) noexcept = default;
  copy_assignable_if &operator=(const copy_assignable_if &) & noexcept = delete;
  copy_assignable_if &operator=(copy_assignable_if &&) & noexcept = default;
};
} // namespace detail

template <typename T>
class Slice final
    : private detail::copy_assignable_if<std::is_const<T>::value> {
public:
  using value_type = T;

  Slice() noexcept;
  Slice(T *, std::size_t count) noexcept;

  template <typename C>
  explicit Slice(C &c) : Slice(c.data(), c.size()) {}

  Slice &operator=(const Slice<T> &) & noexcept = default;
  Slice &operator=(Slice<T> &&) & noexcept = default;

  T *data() const noexcept;
  std::size_t size() const noexcept;
  std::size_t length() const noexcept;
  bool empty() const noexcept;

  T &operator[](std::size_t n) const noexcept;
  T &at(std::size_t n) const;
  T &front() const noexcept;
  T &back() const noexcept;

  Slice(const Slice<T> &) noexcept = default;
  ~Slice() noexcept = default;

  class iterator;
  iterator begin() const noexcept;
  iterator end() const noexcept;

  void swap(Slice &) noexcept;

private:
  class uninit;
  Slice(uninit) noexcept;
  friend impl<Slice>;
  friend void sliceInit(void *, const void *, std::size_t) noexcept;
  friend void *slicePtr(const void *) noexcept;
  friend std::size_t sliceLen(const void *) noexcept;

  std::array<std::uintptr_t, 2> repr;
};

#ifdef __cpp_deduction_guides
template <typename C>
explicit Slice(C &c)
    -> Slice<std::remove_reference_t<decltype(*std::declval<C>().data())>>;
#endif // __cpp_deduction_guides

template <typename T>
class Slice<T>::iterator final {
public:
#if __cplusplus >= 202002L
  using iterator_category = std::contiguous_iterator_tag;
#else
  using iterator_category = std::random_access_iterator_tag;
#endif
  using value_type = T;
  using difference_type = std::ptrdiff_t;
  using pointer = typename std::add_pointer<T>::type;
  using reference = typename std::add_lvalue_reference<T>::type;

  reference operator*() const noexcept;
  pointer operator->() const noexcept;
  reference operator[](difference_type) const noexcept;

  iterator &operator++() noexcept;
  iterator operator++(int) noexcept;
  iterator &operator--() noexcept;
  iterator operator--(int) noexcept;

  iterator &operator+=(difference_type) noexcept;
  iterator &operator-=(difference_type) noexcept;
  iterator operator+(difference_type) const noexcept;
  friend inline iterator operator+(difference_type lhs, iterator rhs) noexcept {
    return rhs + lhs;
  }
  iterator operator-(difference_type) const noexcept;
  difference_type operator-(const iterator &) const noexcept;

  bool operator==(const iterator &) const noexcept;
  bool operator!=(const iterator &) const noexcept;
  bool operator<(const iterator &) const noexcept;
  bool operator<=(const iterator &) const noexcept;
  bool operator>(const iterator &) const noexcept;
  bool operator>=(const iterator &) const noexcept;

private:
  friend class Slice;
  void *pos;
  std::size_t stride;
};

#if __cplusplus >= 202002L
static_assert(std::ranges::contiguous_range<rust::Slice<const uint8_t>>);
static_assert(std::contiguous_iterator<rust::Slice<const uint8_t>::iterator>);
#endif

template <typename T>
Slice<T>::Slice() noexcept {
  sliceInit(this, reinterpret_cast<void *>(align_of<T>()), 0);
}

template <typename T>
Slice<T>::Slice(T *s, std::size_t count) noexcept {
  assert(s != nullptr || count == 0);
  sliceInit(this,
            s == nullptr && count == 0
                ? reinterpret_cast<void *>(align_of<T>())
                : const_cast<typename std::remove_const<T>::type *>(s),
            count);
}

template <typename T>
T *Slice<T>::data() const noexcept {
  return reinterpret_cast<T *>(slicePtr(this));
}

template <typename T>
std::size_t Slice<T>::size() const noexcept {
  return sliceLen(this);
}

template <typename T>
std::size_t Slice<T>::length() const noexcept {
  return this->size();
}

template <typename T>
bool Slice<T>::empty() const noexcept {
  return this->size() == 0;
}

template <typename T>
T &Slice<T>::operator[](std::size_t n) const noexcept {
  assert(n < this->size());
  auto ptr = static_cast<char *>(slicePtr(this)) + size_of<T>() * n;
  return *reinterpret_cast<T *>(ptr);
}

template <typename T>
T &Slice<T>::at(std::size_t n) const {
  if (n >= this->size()) {
    panic<std::out_of_range>("rust::Slice index out of range");
  }
  return (*this)[n];
}

template <typename T>
T &Slice<T>::front() const noexcept {
  assert(!this->empty());
  return (*this)[0];
}

template <typename T>
T &Slice<T>::back() const noexcept {
  assert(!this->empty());
  return (*this)[this->size() - 1];
}

template <typename T>
typename Slice<T>::iterator::reference
Slice<T>::iterator::operator*() const noexcept {
  return *static_cast<T *>(this->pos);
}

template <typename T>
typename Slice<T>::iterator::pointer
Slice<T>::iterator::operator->() const noexcept {
  return static_cast<T *>(this->pos);
}

template <typename T>
typename Slice<T>::iterator::reference Slice<T>::iterator::operator[](
    typename Slice<T>::iterator::difference_type n) const noexcept {
  auto ptr = static_cast<char *>(this->pos) + this->stride * n;
  return *reinterpret_cast<T *>(ptr);
}

template <typename T>
typename Slice<T>::iterator &Slice<T>::iterator::operator++() noexcept {
  this->pos = static_cast<char *>(this->pos) + this->stride;
  return *this;
}

template <typename T>
typename Slice<T>::iterator Slice<T>::iterator::operator++(int) noexcept {
  auto ret = iterator(*this);
  this->pos = static_cast<char *>(this->pos) + this->stride;
  return ret;
}

template <typename T>
typename Slice<T>::iterator &Slice<T>::iterator::operator--() noexcept {
  this->pos = static_cast<char *>(this->pos) - this->stride;
  return *this;
}

template <typename T>
typename Slice<T>::iterator Slice<T>::iterator::operator--(int) noexcept {
  auto ret = iterator(*this);
  this->pos = static_cast<char *>(this->pos) - this->stride;
  return ret;
}

template <typename T>
typename Slice<T>::iterator &Slice<T>::iterator::operator+=(
    typename Slice<T>::iterator::difference_type n) noexcept {
  this->pos = static_cast<char *>(this->pos) + this->stride * n;
  return *this;
}

template <typename T>
typename Slice<T>::iterator &Slice<T>::iterator::operator-=(
    typename Slice<T>::iterator::difference_type n) noexcept {
  this->pos = static_cast<char *>(this->pos) - this->stride * n;
  return *this;
}

template <typename T>
typename Slice<T>::iterator Slice<T>::iterator::operator+(
    typename Slice<T>::iterator::difference_type n) const noexcept {
  auto ret = iterator(*this);
  ret.pos = static_cast<char *>(this->pos) + this->stride * n;
  return ret;
}

template <typename T>
typename Slice<T>::iterator Slice<T>::iterator::operator-(
    typename Slice<T>::iterator::difference_type n) const noexcept {
  auto ret = iterator(*this);
  ret.pos = static_cast<char *>(this->pos) - this->stride * n;
  return ret;
}

template <typename T>
typename Slice<T>::iterator::difference_type
Slice<T>::iterator::operator-(const iterator &other) const noexcept {
  auto diff = std::distance(static_cast<char *>(other.pos),
                            static_cast<char *>(this->pos));
  return diff / static_cast<typename Slice<T>::iterator::difference_type>(
                    this->stride);
}

template <typename T>
bool Slice<T>::iterator::operator==(const iterator &other) const noexcept {
  return this->pos == other.pos;
}

template <typename T>
bool Slice<T>::iterator::operator!=(const iterator &other) const noexcept {
  return this->pos != other.pos;
}

template <typename T>
bool Slice<T>::iterator::operator<(const iterator &other) const noexcept {
  return this->pos < other.pos;
}

template <typename T>
bool Slice<T>::iterator::operator<=(const iterator &other) const noexcept {
  return this->pos <= other.pos;
}

template <typename T>
bool Slice<T>::iterator::operator>(const iterator &other) const noexcept {
  return this->pos > other.pos;
}

template <typename T>
bool Slice<T>::iterator::operator>=(const iterator &other) const noexcept {
  return this->pos >= other.pos;
}

template <typename T>
typename Slice<T>::iterator Slice<T>::begin() const noexcept {
  iterator it;
  it.pos = slicePtr(this);
  it.stride = size_of<T>();
  return it;
}

template <typename T>
typename Slice<T>::iterator Slice<T>::end() const noexcept {
  iterator it = this->begin();
  it.pos = static_cast<char *>(it.pos) + it.stride * this->size();
  return it;
}

template <typename T>
void Slice<T>::swap(Slice &rhs) noexcept {
  std::swap(*this, rhs);
}
#endif // CXXBRIDGE1_RUST_SLICE

#ifndef CXXBRIDGE1_RUST_BOX
#define CXXBRIDGE1_RUST_BOX
template <typename T>
class Box final {
public:
  using element_type = T;
  using const_pointer =
      typename std::add_pointer<typename std::add_const<T>::type>::type;
  using pointer = typename std::add_pointer<T>::type;

  Box() = delete;
  Box(Box &&) noexcept;
  ~Box() noexcept;

  explicit Box(const T &);
  explicit Box(T &&);

  Box &operator=(Box &&) & noexcept;

  const T *operator->() const noexcept;
  const T &operator*() const noexcept;
  T *operator->() noexcept;
  T &operator*() noexcept;

  template <typename... Fields>
  static Box in_place(Fields &&...);

  void swap(Box &) noexcept;

  static Box from_raw(T *) noexcept;

  T *into_raw() noexcept;

  /* Deprecated */ using value_type = element_type;

private:
  class uninit;
  class allocation;
  Box(uninit) noexcept;
  void drop() noexcept;

  friend void swap(Box &lhs, Box &rhs) noexcept { lhs.swap(rhs); }

  T *ptr;
};

template <typename T>
class Box<T>::uninit {};

template <typename T>
class Box<T>::allocation {
  static T *alloc() noexcept;
  static void dealloc(T *) noexcept;

public:
  allocation() noexcept : ptr(alloc()) {}
  ~allocation() noexcept {
    if (this->ptr) {
      dealloc(this->ptr);
    }
  }
  T *ptr;
};

template <typename T>
Box<T>::Box(Box &&other) noexcept : ptr(other.ptr) {
  other.ptr = nullptr;
}

template <typename T>
Box<T>::Box(const T &val) {
  allocation alloc;
  ::new (alloc.ptr) T(val);
  this->ptr = alloc.ptr;
  alloc.ptr = nullptr;
}

template <typename T>
Box<T>::Box(T &&val) {
  allocation alloc;
  ::new (alloc.ptr) T(std::move(val));
  this->ptr = alloc.ptr;
  alloc.ptr = nullptr;
}

template <typename T>
Box<T>::~Box() noexcept {
  if (this->ptr) {
    this->drop();
  }
}

template <typename T>
Box<T> &Box<T>::operator=(Box &&other) & noexcept {
  if (this->ptr) {
    this->drop();
  }
  this->ptr = other.ptr;
  other.ptr = nullptr;
  return *this;
}

template <typename T>
const T *Box<T>::operator->() const noexcept {
  return this->ptr;
}

template <typename T>
const T &Box<T>::operator*() const noexcept {
  return *this->ptr;
}

template <typename T>
T *Box<T>::operator->() noexcept {
  return this->ptr;
}

template <typename T>
T &Box<T>::operator*() noexcept {
  return *this->ptr;
}

template <typename T>
template <typename... Fields>
Box<T> Box<T>::in_place(Fields &&...fields) {
  allocation alloc;
  auto ptr = alloc.ptr;
  ::new (ptr) T{std::forward<Fields>(fields)...};
  alloc.ptr = nullptr;
  return from_raw(ptr);
}

template <typename T>
void Box<T>::swap(Box &rhs) noexcept {
  using std::swap;
  swap(this->ptr, rhs.ptr);
}

template <typename T>
Box<T> Box<T>::from_raw(T *raw) noexcept {
  Box box = uninit{};
  box.ptr = raw;
  return box;
}

template <typename T>
T *Box<T>::into_raw() noexcept {
  T *raw = this->ptr;
  this->ptr = nullptr;
  return raw;
}

template <typename T>
Box<T>::Box(uninit) noexcept {}
#endif // CXXBRIDGE1_RUST_BOX

#ifndef CXXBRIDGE1_RUST_BITCOPY_T
#define CXXBRIDGE1_RUST_BITCOPY_T
struct unsafe_bitcopy_t final {
  explicit unsafe_bitcopy_t() = default;
};
#endif // CXXBRIDGE1_RUST_BITCOPY_T

#ifndef CXXBRIDGE1_RUST_VEC
#define CXXBRIDGE1_RUST_VEC
template <typename T>
class Vec final {
public:
  using value_type = T;

  Vec() noexcept;
  Vec(std::initializer_list<T>);
  Vec(const Vec &);
  Vec(Vec &&) noexcept;
  ~Vec() noexcept;

  Vec &operator=(Vec &&) & noexcept;
  Vec &operator=(const Vec &) &;

  std::size_t size() const noexcept;
  bool empty() const noexcept;
  const T *data() const noexcept;
  T *data() noexcept;
  std::size_t capacity() const noexcept;

  const T &operator[](std::size_t n) const noexcept;
  const T &at(std::size_t n) const;
  const T &front() const noexcept;
  const T &back() const noexcept;

  T &operator[](std::size_t n) noexcept;
  T &at(std::size_t n);
  T &front() noexcept;
  T &back() noexcept;

  void reserve(std::size_t new_cap);
  void push_back(const T &value);
  void push_back(T &&value);
  template <typename... Args>
  void emplace_back(Args &&...args);
  void truncate(std::size_t len);
  void clear();

  using iterator = typename Slice<T>::iterator;
  iterator begin() noexcept;
  iterator end() noexcept;

  using const_iterator = typename Slice<const T>::iterator;
  const_iterator begin() const noexcept;
  const_iterator end() const noexcept;
  const_iterator cbegin() const noexcept;
  const_iterator cend() const noexcept;

  void swap(Vec &) noexcept;

  Vec(unsafe_bitcopy_t, const Vec &) noexcept;

private:
  void reserve_total(std::size_t new_cap) noexcept;
  void set_len(std::size_t len) noexcept;
  void drop() noexcept;

  friend void swap(Vec &lhs, Vec &rhs) noexcept { lhs.swap(rhs); }

  std::array<std::uintptr_t, 3> repr;
};

template <typename T>
Vec<T>::Vec(std::initializer_list<T> init) : Vec{} {
  this->reserve_total(init.size());
  std::move(init.begin(), init.end(), std::back_inserter(*this));
}

template <typename T>
Vec<T>::Vec(const Vec &other) : Vec() {
  this->reserve_total(other.size());
  std::copy(other.begin(), other.end(), std::back_inserter(*this));
}

template <typename T>
Vec<T>::Vec(Vec &&other) noexcept : repr(other.repr) {
  new (&other) Vec();
}

template <typename T>
Vec<T>::~Vec() noexcept {
  this->drop();
}

template <typename T>
Vec<T> &Vec<T>::operator=(Vec &&other) & noexcept {
  this->drop();
  this->repr = other.repr;
  new (&other) Vec();
  return *this;
}

template <typename T>
Vec<T> &Vec<T>::operator=(const Vec &other) & {
  if (this != &other) {
    this->drop();
    new (this) Vec(other);
  }
  return *this;
}

template <typename T>
bool Vec<T>::empty() const noexcept {
  return this->size() == 0;
}

template <typename T>
T *Vec<T>::data() noexcept {
  return const_cast<T *>(const_cast<const Vec<T> *>(this)->data());
}

template <typename T>
const T &Vec<T>::operator[](std::size_t n) const noexcept {
  assert(n < this->size());
  auto data = reinterpret_cast<const char *>(this->data());
  return *reinterpret_cast<const T *>(data + n * size_of<T>());
}

template <typename T>
const T &Vec<T>::at(std::size_t n) const {
  if (n >= this->size()) {
    panic<std::out_of_range>("rust::Vec index out of range");
  }
  return (*this)[n];
}

template <typename T>
const T &Vec<T>::front() const noexcept {
  assert(!this->empty());
  return (*this)[0];
}

template <typename T>
const T &Vec<T>::back() const noexcept {
  assert(!this->empty());
  return (*this)[this->size() - 1];
}

template <typename T>
T &Vec<T>::operator[](std::size_t n) noexcept {
  assert(n < this->size());
  auto data = reinterpret_cast<char *>(this->data());
  return *reinterpret_cast<T *>(data + n * size_of<T>());
}

template <typename T>
T &Vec<T>::at(std::size_t n) {
  if (n >= this->size()) {
    panic<std::out_of_range>("rust::Vec index out of range");
  }
  return (*this)[n];
}

template <typename T>
T &Vec<T>::front() noexcept {
  assert(!this->empty());
  return (*this)[0];
}

template <typename T>
T &Vec<T>::back() noexcept {
  assert(!this->empty());
  return (*this)[this->size() - 1];
}

template <typename T>
void Vec<T>::reserve(std::size_t new_cap) {
  this->reserve_total(new_cap);
}

template <typename T>
void Vec<T>::push_back(const T &value) {
  this->emplace_back(value);
}

template <typename T>
void Vec<T>::push_back(T &&value) {
  this->emplace_back(std::move(value));
}

template <typename T>
template <typename... Args>
void Vec<T>::emplace_back(Args &&...args) {
  auto size = this->size();
  this->reserve_total(size + 1);
  ::new (reinterpret_cast<T *>(reinterpret_cast<char *>(this->data()) +
                               size * size_of<T>()))
      T(std::forward<Args>(args)...);
  this->set_len(size + 1);
}

template <typename T>
void Vec<T>::clear() {
  this->truncate(0);
}

template <typename T>
typename Vec<T>::iterator Vec<T>::begin() noexcept {
  return Slice<T>(this->data(), this->size()).begin();
}

template <typename T>
typename Vec<T>::iterator Vec<T>::end() noexcept {
  return Slice<T>(this->data(), this->size()).end();
}

template <typename T>
typename Vec<T>::const_iterator Vec<T>::begin() const noexcept {
  return this->cbegin();
}

template <typename T>
typename Vec<T>::const_iterator Vec<T>::end() const noexcept {
  return this->cend();
}

template <typename T>
typename Vec<T>::const_iterator Vec<T>::cbegin() const noexcept {
  return Slice<const T>(this->data(), this->size()).begin();
}

template <typename T>
typename Vec<T>::const_iterator Vec<T>::cend() const noexcept {
  return Slice<const T>(this->data(), this->size()).end();
}

template <typename T>
void Vec<T>::swap(Vec &rhs) noexcept {
  using std::swap;
  swap(this->repr, rhs.repr);
}

template <typename T>
Vec<T>::Vec(unsafe_bitcopy_t, const Vec &bits) noexcept : repr(bits.repr) {}
#endif // CXXBRIDGE1_RUST_VEC

#ifndef CXXBRIDGE1_RUST_ERROR
#define CXXBRIDGE1_RUST_ERROR
class Error final : public std::exception {
public:
  Error(const Error &);
  Error(Error &&) noexcept;
  ~Error() noexcept override;

  Error &operator=(const Error &) &;
  Error &operator=(Error &&) & noexcept;

  const char *what() const noexcept override;

private:
  Error() noexcept = default;
  friend impl<Error>;
  const char *msg;
  std::size_t len;
};
#endif // CXXBRIDGE1_RUST_ERROR

#ifndef CXXBRIDGE1_RUST_OPAQUE
#define CXXBRIDGE1_RUST_OPAQUE
class Opaque {
public:
  Opaque() = delete;
  Opaque(const Opaque &) = delete;
  ~Opaque() = delete;
};
#endif // CXXBRIDGE1_RUST_OPAQUE

#ifndef CXXBRIDGE1_IS_COMPLETE
#define CXXBRIDGE1_IS_COMPLETE
namespace detail {
namespace {
template <typename T, typename = std::size_t>
struct is_complete : std::false_type {};
template <typename T>
struct is_complete<T, decltype(sizeof(T))> : std::true_type {};
} // namespace
} // namespace detail
#endif // CXXBRIDGE1_IS_COMPLETE

#ifndef CXXBRIDGE1_LAYOUT
#define CXXBRIDGE1_LAYOUT
class layout {
  template <typename T>
  friend std::size_t size_of();
  template <typename T>
  friend std::size_t align_of();
  template <typename T>
  static typename std::enable_if<std::is_base_of<Opaque, T>::value,
                                 std::size_t>::type
  do_size_of() {
    return T::layout::size();
  }
  template <typename T>
  static typename std::enable_if<!std::is_base_of<Opaque, T>::value,
                                 std::size_t>::type
  do_size_of() {
    return sizeof(T);
  }
  template <typename T>
  static
      typename std::enable_if<detail::is_complete<T>::value, std::size_t>::type
      size_of() {
    return do_size_of<T>();
  }
  template <typename T>
  static typename std::enable_if<std::is_base_of<Opaque, T>::value,
                                 std::size_t>::type
  do_align_of() {
    return T::layout::align();
  }
  template <typename T>
  static typename std::enable_if<!std::is_base_of<Opaque, T>::value,
                                 std::size_t>::type
  do_align_of() {
    return alignof(T);
  }
  template <typename T>
  static
      typename std::enable_if<detail::is_complete<T>::value, std::size_t>::type
      align_of() {
    return do_align_of<T>();
  }
};

template <typename T>
std::size_t size_of() {
  return layout::size_of<T>();
}

template <typename T>
std::size_t align_of() {
  return layout::align_of<T>();
}
#endif // CXXBRIDGE1_LAYOUT

namespace repr {
struct PtrLen final {
  void *ptr;
  ::std::size_t len;
};
} // namespace repr

namespace detail {
template <typename T, typename = void *>
struct operator_new {
  void *operator()(::std::size_t sz) { return ::operator new(sz); }
};

template <typename T>
struct operator_new<T, decltype(T::operator new(sizeof(T)))> {
  void *operator()(::std::size_t sz) { return T::operator new(sz); }
};
} // namespace detail

template <typename T>
union ManuallyDrop {
  T value;
  ManuallyDrop(T &&value) : value(::std::move(value)) {}
  ~ManuallyDrop() {}
};

template <typename T>
union MaybeUninit {
  T value;
  void *operator new(::std::size_t sz) { return detail::operator_new<T>{}(sz); }
  MaybeUninit() {}
  ~MaybeUninit() {}
};

namespace {
template <>
class impl<Error> final {
public:
  static Error error(repr::PtrLen repr) noexcept {
    Error error;
    error.msg = static_cast<char const *>(repr.ptr);
    error.len = repr.len;
    return error;
  }
};

template <bool> struct deleter_if {
  template <typename T> void operator()(T *) {}
};
template <> struct deleter_if<true> {
  template <typename T> void operator()(T *ptr) { ptr->~T(); }
};

template <typename T, bool = ::rust::detail::is_complete<T>::value>
struct is_destructible : ::std::false_type {};
template <typename T>
struct is_destructible<T, true> : ::std::is_destructible<T> {};
template <typename T>
struct is_destructible<T[], false> : is_destructible<T> {};
template <typename T, bool = ::rust::is_destructible<T>::value>
struct shared_ptr_if_destructible {
  explicit shared_ptr_if_destructible(typename ::std::shared_ptr<T>::element_type *) {}
};
template <typename T>
struct shared_ptr_if_destructible<T, true> : ::std::shared_ptr<T> {
  using ::std::shared_ptr<T>::shared_ptr;
};
} // namespace
} // namespace cxxbridge1
} // namespace rust

#if __cplusplus >= 201402L
#define CXX_DEFAULT_VALUE(value) = value
#else
#define CXX_DEFAULT_VALUE(value)
#endif

namespace facebook {
  namespace eden {
    using FetchCause = ::facebook::eden::FetchCause;
    using TreeEntryType = ::facebook::eden::TreeEntryType;
    using HgObjectIdFormat = ::facebook::eden::HgObjectIdFormat;
  }
}
namespace sapling {
  enum class FetchMode : ::std::uint8_t;
  struct TreeAuxData;
  struct Request;
  struct GlobFilesData;
  struct FileAuxData;
  using BackingStoreErrorKind = ::sapling::BackingStoreErrorKind;
  using SaplingBackingStoreError = ::sapling::SaplingBackingStoreError;
  using GetTreeBatchResolver = ::sapling::GetTreeBatchResolver;
  using GetTreeAuxBatchResolver = ::sapling::GetTreeAuxBatchResolver;
  using GetBlobBatchResolver = ::sapling::GetBlobBatchResolver;
  using GetFileAuxBatchResolver = ::sapling::GetFileAuxBatchResolver;
  using TreeBuilder = ::sapling::TreeBuilder;
  struct GetTreeResult;
  struct GetTreeAuxResult;
  struct GetBlobResult;
  struct GetFileAuxResult;
  struct GetGlobFilesResult;
  struct BackingStore;
}

namespace facebook {
namespace eden {
static_assert(::std::is_enum<FetchCause>::value, "expected enum");
static_assert(sizeof(FetchCause) == sizeof(::std::uint8_t), "incorrect size");
static_assert(static_cast<::std::uint8_t>(FetchCause::Unknown) == 0, "disagrees with the value in #[cxx::bridge]");
static_assert(static_cast<::std::uint8_t>(FetchCause::Prefetch) == 1, "disagrees with the value in #[cxx::bridge]");
static_assert(static_cast<::std::uint8_t>(FetchCause::Thrift) == 2, "disagrees with the value in #[cxx::bridge]");
static_assert(static_cast<::std::uint8_t>(FetchCause::Fs) == 3, "disagrees with the value in #[cxx::bridge]");
} // namespace eden
} // namespace facebook

namespace sapling {
#ifndef CXXBRIDGE1_ENUM_sapling$FetchMode
#define CXXBRIDGE1_ENUM_sapling$FetchMode
enum class FetchMode : ::std::uint8_t {
  // The fetch may hit remote servers.
  AllowRemote = 0,
  // The fetch is limited to RAM and disk.
  LocalOnly = 1,
  // The fetch is only hits remote servers.
  RemoteOnly = 2,
};
#endif // CXXBRIDGE1_ENUM_sapling$FetchMode
} // namespace sapling

namespace facebook {
namespace eden {
static_assert(::std::is_enum<TreeEntryType>::value, "expected enum");
static_assert(sizeof(TreeEntryType) == sizeof(::std::uint8_t), "incorrect size");
static_assert(static_cast<::std::uint8_t>(TreeEntryType::TREE) == 0, "disagrees with the value in #[cxx::bridge]");
static_assert(static_cast<::std::uint8_t>(TreeEntryType::REGULAR_FILE) == 1, "disagrees with the value in #[cxx::bridge]");
static_assert(static_cast<::std::uint8_t>(TreeEntryType::EXECUTABLE_FILE) == 2, "disagrees with the value in #[cxx::bridge]");
static_assert(static_cast<::std::uint8_t>(TreeEntryType::SYMLINK) == 3, "disagrees with the value in #[cxx::bridge]");
} // namespace eden
} // namespace facebook

namespace sapling {
#ifndef CXXBRIDGE1_STRUCT_sapling$TreeAuxData
#define CXXBRIDGE1_STRUCT_sapling$TreeAuxData
struct TreeAuxData final {
  ::std::uint64_t digest_size CXX_DEFAULT_VALUE(0);
  ::std::array<::std::uint8_t, 32> digest_hash;

  using IsRelocatable = ::std::true_type;
};
#endif // CXXBRIDGE1_STRUCT_sapling$TreeAuxData

#ifndef CXXBRIDGE1_STRUCT_sapling$Request
#define CXXBRIDGE1_STRUCT_sapling$Request
struct Request final {
  ::rust::Slice<::std::uint8_t const> oid;
  ::facebook::eden::FetchCause cause;
  ::std::uint32_t pid CXX_DEFAULT_VALUE(0);

  using IsRelocatable = ::std::true_type;
};
#endif // CXXBRIDGE1_STRUCT_sapling$Request

#ifndef CXXBRIDGE1_STRUCT_sapling$GlobFilesData
#define CXXBRIDGE1_STRUCT_sapling$GlobFilesData
struct GlobFilesData final {
  ::rust::Vec<::rust::String> files;

  using IsRelocatable = ::std::true_type;
};
#endif // CXXBRIDGE1_STRUCT_sapling$GlobFilesData

#ifndef CXXBRIDGE1_STRUCT_sapling$FileAuxData
#define CXXBRIDGE1_STRUCT_sapling$FileAuxData
struct FileAuxData final {
  ::std::uint64_t total_size CXX_DEFAULT_VALUE(0);
  ::std::array<::std::uint8_t, 20> content_sha1;
  ::std::array<::std::uint8_t, 32> content_blake3;

  using IsRelocatable = ::std::true_type;
};
#endif // CXXBRIDGE1_STRUCT_sapling$FileAuxData
} // namespace sapling

namespace facebook {
namespace eden {
static_assert(::std::is_enum<HgObjectIdFormat>::value, "expected enum");
static_assert(sizeof(HgObjectIdFormat) == sizeof(::std::uint8_t), "incorrect size");
static_assert(static_cast<::std::uint8_t>(HgObjectIdFormat::WithPath) == 0, "disagrees with the value in #[cxx::bridge]");
static_assert(static_cast<::std::uint8_t>(HgObjectIdFormat::HashOnly) == 1, "disagrees with the value in #[cxx::bridge]");
} // namespace eden
} // namespace facebook

namespace sapling {
static_assert(::std::is_enum<BackingStoreErrorKind>::value, "expected enum");
static_assert(sizeof(BackingStoreErrorKind) == sizeof(::std::uint8_t), "incorrect size");
static_assert(static_cast<::std::uint8_t>(BackingStoreErrorKind::Generic) == 0, "disagrees with the value in #[cxx::bridge]");
static_assert(static_cast<::std::uint8_t>(BackingStoreErrorKind::Network) == 1, "disagrees with the value in #[cxx::bridge]");
static_assert(static_cast<::std::uint8_t>(BackingStoreErrorKind::IO) == 2, "disagrees with the value in #[cxx::bridge]");
static_assert(static_cast<::std::uint8_t>(BackingStoreErrorKind::DataCorruption) == 3, "disagrees with the value in #[cxx::bridge]");

#ifndef CXXBRIDGE1_STRUCT_sapling$GetTreeResult
#define CXXBRIDGE1_STRUCT_sapling$GetTreeResult
struct GetTreeResult final {
  ::std::unique_ptr<::sapling::SaplingBackingStoreError> error;

  using IsRelocatable = ::std::true_type;
};
#endif // CXXBRIDGE1_STRUCT_sapling$GetTreeResult

#ifndef CXXBRIDGE1_STRUCT_sapling$GetTreeAuxResult
#define CXXBRIDGE1_STRUCT_sapling$GetTreeAuxResult
struct GetTreeAuxResult final {
  ::std::shared_ptr<::sapling::TreeAuxData> data;
  ::std::unique_ptr<::sapling::SaplingBackingStoreError> error;

  using IsRelocatable = ::std::true_type;
};
#endif // CXXBRIDGE1_STRUCT_sapling$GetTreeAuxResult

#ifndef CXXBRIDGE1_STRUCT_sapling$GetBlobResult
#define CXXBRIDGE1_STRUCT_sapling$GetBlobResult
struct GetBlobResult final {
  ::std::unique_ptr<::folly::IOBuf> data;
  ::std::unique_ptr<::sapling::SaplingBackingStoreError> error;

  using IsRelocatable = ::std::true_type;
};
#endif // CXXBRIDGE1_STRUCT_sapling$GetBlobResult

#ifndef CXXBRIDGE1_STRUCT_sapling$GetFileAuxResult
#define CXXBRIDGE1_STRUCT_sapling$GetFileAuxResult
struct GetFileAuxResult final {
  ::std::shared_ptr<::sapling::FileAuxData> data;
  ::std::unique_ptr<::sapling::SaplingBackingStoreError> error;

  using IsRelocatable = ::std::true_type;
};
#endif // CXXBRIDGE1_STRUCT_sapling$GetFileAuxResult

#ifndef CXXBRIDGE1_STRUCT_sapling$GetGlobFilesResult
#define CXXBRIDGE1_STRUCT_sapling$GetGlobFilesResult
struct GetGlobFilesResult final {
  ::std::shared_ptr<::sapling::GlobFilesData> data;
  ::std::unique_ptr<::sapling::SaplingBackingStoreError> error;

  using IsRelocatable = ::std::true_type;
};
#endif // CXXBRIDGE1_STRUCT_sapling$GetGlobFilesResult

#ifndef CXXBRIDGE1_STRUCT_sapling$BackingStore
#define CXXBRIDGE1_STRUCT_sapling$BackingStore
struct BackingStore final : public ::rust::Opaque {
  ~BackingStore() = delete;

private:
  friend ::rust::layout;
  struct layout {
    static ::std::size_t size() noexcept;
    static ::std::size_t align() noexcept;
  };
};
#endif // CXXBRIDGE1_STRUCT_sapling$BackingStore

extern "C" {
::sapling::SaplingBackingStoreError *sapling$cxxbridge1$194$backingstore_error(::rust::Str msg, ::sapling::BackingStoreErrorKind kind) noexcept {
  ::std::unique_ptr<::sapling::SaplingBackingStoreError> (*backingstore_error$)(::rust::Str, ::sapling::BackingStoreErrorKind) = ::sapling::backingstore_error;
  return backingstore_error$(msg, kind).release();
}

::sapling::SaplingBackingStoreError *sapling$cxxbridge1$194$backingstore_error_with_code(::rust::Str msg, ::sapling::BackingStoreErrorKind kind, ::std::int32_t code) noexcept {
  ::std::unique_ptr<::sapling::SaplingBackingStoreError> (*backingstore_error_with_code$)(::rust::Str, ::sapling::BackingStoreErrorKind, ::std::int32_t) = ::sapling::backingstore_error_with_code;
  return backingstore_error_with_code$(msg, kind, code).release();
}

void sapling$cxxbridge1$194$sapling_backingstore_get_tree_batch_handler(::std::shared_ptr<::sapling::GetTreeBatchResolver> *resolve_state, ::std::size_t index, ::sapling::SaplingBackingStoreError *error, ::sapling::TreeBuilder *builder) noexcept {
  void (*sapling_backingstore_get_tree_batch_handler$)(::std::shared_ptr<::sapling::GetTreeBatchResolver>, ::std::size_t, ::std::unique_ptr<::sapling::SaplingBackingStoreError>, ::std::unique_ptr<::sapling::TreeBuilder>) = ::sapling::sapling_backingstore_get_tree_batch_handler;
  sapling_backingstore_get_tree_batch_handler$(::std::move(*resolve_state), index, ::std::unique_ptr<::sapling::SaplingBackingStoreError>(error), ::std::unique_ptr<::sapling::TreeBuilder>(builder));
}

void sapling$cxxbridge1$194$sapling_backingstore_get_tree_aux_batch_handler(::std::shared_ptr<::sapling::GetTreeAuxBatchResolver> *resolve_state, ::std::size_t index, ::sapling::SaplingBackingStoreError *error, ::std::shared_ptr<::sapling::TreeAuxData> *tree) noexcept {
  void (*sapling_backingstore_get_tree_aux_batch_handler$)(::std::shared_ptr<::sapling::GetTreeAuxBatchResolver>, ::std::size_t, ::std::unique_ptr<::sapling::SaplingBackingStoreError>, ::std::shared_ptr<::sapling::TreeAuxData>) = ::sapling::sapling_backingstore_get_tree_aux_batch_handler;
  sapling_backingstore_get_tree_aux_batch_handler$(::std::move(*resolve_state), index, ::std::unique_ptr<::sapling::SaplingBackingStoreError>(error), ::std::move(*tree));
}

void sapling$cxxbridge1$194$sapling_backingstore_get_blob_batch_handler(::std::shared_ptr<::sapling::GetBlobBatchResolver> *resolve_state, ::std::size_t index, ::sapling::SaplingBackingStoreError *error, ::folly::IOBuf *blob) noexcept {
  void (*sapling_backingstore_get_blob_batch_handler$)(::std::shared_ptr<::sapling::GetBlobBatchResolver>, ::std::size_t, ::std::unique_ptr<::sapling::SaplingBackingStoreError>, ::std::unique_ptr<::folly::IOBuf>) = ::sapling::sapling_backingstore_get_blob_batch_handler;
  sapling_backingstore_get_blob_batch_handler$(::std::move(*resolve_state), index, ::std::unique_ptr<::sapling::SaplingBackingStoreError>(error), ::std::unique_ptr<::folly::IOBuf>(blob));
}

void sapling$cxxbridge1$194$sapling_backingstore_get_file_aux_batch_handler(::std::shared_ptr<::sapling::GetFileAuxBatchResolver> *resolve_state, ::std::size_t index, ::sapling::SaplingBackingStoreError *error, ::std::shared_ptr<::sapling::FileAuxData> *blob) noexcept {
  void (*sapling_backingstore_get_file_aux_batch_handler$)(::std::shared_ptr<::sapling::GetFileAuxBatchResolver>, ::std::size_t, ::std::unique_ptr<::sapling::SaplingBackingStoreError>, ::std::shared_ptr<::sapling::FileAuxData>) = ::sapling::sapling_backingstore_get_file_aux_batch_handler;
  sapling_backingstore_get_file_aux_batch_handler$(::std::move(*resolve_state), index, ::std::unique_ptr<::sapling::SaplingBackingStoreError>(error), ::std::move(*blob));
}

::sapling::TreeBuilder *sapling$cxxbridge1$194$new_builder(bool case_sensitive, ::facebook::eden::HgObjectIdFormat oid_format, ::rust::Slice<::std::uint8_t const> oid) noexcept {
  ::std::unique_ptr<::sapling::TreeBuilder> (*new_builder$)(bool, ::facebook::eden::HgObjectIdFormat, ::rust::Slice<::std::uint8_t const>) = ::sapling::new_builder;
  return new_builder$(case_sensitive, oid_format, oid).release();
}

void sapling$cxxbridge1$194$TreeBuilder$add_entry(::sapling::TreeBuilder &self, ::rust::Str name, ::std::array<::std::uint8_t, 20> const &hg_node, ::facebook::eden::TreeEntryType ttype) noexcept {
  void (::sapling::TreeBuilder::*add_entry$)(::rust::Str, ::std::array<::std::uint8_t, 20> const &, ::facebook::eden::TreeEntryType) = &::sapling::TreeBuilder::add_entry;
  (self.*add_entry$)(name, hg_node, ttype);
}

void sapling$cxxbridge1$194$TreeBuilder$add_entry_with_aux_data(::sapling::TreeBuilder &self, ::rust::Str name, ::std::array<::std::uint8_t, 20> const &hg_node, ::facebook::eden::TreeEntryType ttype, ::std::uint64_t size, ::std::array<::std::uint8_t, 20> const &sha1, ::std::array<::std::uint8_t, 32> const &blake3) noexcept {
  void (::sapling::TreeBuilder::*add_entry_with_aux_data$)(::rust::Str, ::std::array<::std::uint8_t, 20> const &, ::facebook::eden::TreeEntryType, ::std::uint64_t, ::std::array<::std::uint8_t, 20> const &, ::std::array<::std::uint8_t, 32> const &) = &::sapling::TreeBuilder::add_entry_with_aux_data;
  (self.*add_entry_with_aux_data$)(name, hg_node, ttype, size, sha1, blake3);
}

void sapling$cxxbridge1$194$TreeBuilder$mark_missing(::sapling::TreeBuilder &self) noexcept {
  void (::sapling::TreeBuilder::*mark_missing$)() = &::sapling::TreeBuilder::mark_missing;
  (self.*mark_missing$)();
}

void sapling$cxxbridge1$194$TreeBuilder$reserve(::sapling::TreeBuilder &self, ::std::size_t capacity) noexcept {
  void (::sapling::TreeBuilder::*reserve$)(::std::size_t) = &::sapling::TreeBuilder::reserve;
  (self.*reserve$)(capacity);
}

void sapling$cxxbridge1$194$TreeBuilder$set_aux_data(::sapling::TreeBuilder &self, ::std::array<::std::uint8_t, 32> const &digest, ::std::uint64_t size) noexcept {
  void (::sapling::TreeBuilder::*set_aux_data$)(::std::array<::std::uint8_t, 32> const &, ::std::uint64_t) = &::sapling::TreeBuilder::set_aux_data;
  (self.*set_aux_data$)(digest, size);
}

::std::size_t sapling$cxxbridge1$194$TreeBuilder$num_files(::sapling::TreeBuilder const &self) noexcept {
  ::std::size_t (::sapling::TreeBuilder::*num_files$)() const = &::sapling::TreeBuilder::num_files;
  return (self.*num_files$)();
}

::std::size_t sapling$cxxbridge1$194$TreeBuilder$num_dirs(::sapling::TreeBuilder const &self) noexcept {
  ::std::size_t (::sapling::TreeBuilder::*num_dirs$)() const = &::sapling::TreeBuilder::num_dirs;
  return (self.*num_dirs$)();
}
::std::size_t sapling$cxxbridge1$194$BackingStore$operator$sizeof() noexcept;
::std::size_t sapling$cxxbridge1$194$BackingStore$operator$alignof() noexcept;

::rust::repr::PtrLen sapling$cxxbridge1$194$sapling_backingstore_new(::rust::Slice<char const> repository, ::rust::Slice<char const> mount, ::std::string const &walk_mode, ::rust::Box<::sapling::BackingStore> *return$) noexcept;

::rust::repr::PtrLen sapling$cxxbridge1$194$sapling_backingstore_get_name(::sapling::BackingStore const &store, ::rust::String *return$) noexcept;

::rust::repr::PtrLen sapling$cxxbridge1$194$sapling_backingstore_get_manifest(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> node, ::std::array<::std::uint8_t, 20> *return$) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_get_tree(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> node, ::sapling::TreeBuilder &tree_builder, ::sapling::FetchMode fetch_mode, ::sapling::GetTreeResult *return$) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_get_tree_batch(::sapling::BackingStore const &store, ::rust::Slice<::sapling::Request const> requests, ::sapling::FetchMode fetch_mode, ::facebook::eden::HgObjectIdFormat oid_format, bool case_sensitive, ::std::shared_ptr<::sapling::GetTreeBatchResolver> *resolver) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_get_tree_aux(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> node, ::sapling::FetchMode fetch_mode, ::sapling::GetTreeAuxResult *return$) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_get_tree_aux_batch(::sapling::BackingStore const &store, ::rust::Slice<::sapling::Request const> requests, ::sapling::FetchMode fetch_mode, ::std::shared_ptr<::sapling::GetTreeAuxBatchResolver> *resolver) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_get_blob(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> node, ::sapling::FetchMode fetch_mode, ::sapling::GetBlobResult *return$) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_get_blob_batch(::sapling::BackingStore const &store, ::rust::Slice<::sapling::Request const> requests, ::sapling::FetchMode fetch_mode, bool allow_ignore_result, ::std::shared_ptr<::sapling::GetBlobBatchResolver> *resolver) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_get_file_aux(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> node, ::sapling::FetchMode fetch_mode, ::sapling::GetFileAuxResult *return$) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_get_file_aux_batch(::sapling::BackingStore const &store, ::rust::Slice<::sapling::Request const> requests, ::sapling::FetchMode fetch_mode, ::std::shared_ptr<::sapling::GetFileAuxBatchResolver> *resolver) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_flush(::sapling::BackingStore const &store) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_get_glob_files(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> commit_id, ::rust::Vec<::rust::String> *suffixes, ::rust::Vec<::rust::String> *prefixes, ::sapling::GetGlobFilesResult *return$) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_witness_file_read(::sapling::BackingStore const &store, ::rust::Str path, bool local, ::std::uint32_t pid) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_witness_dir_read(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> path, ::std::size_t num_files, ::std::size_t num_dirs, bool local, ::std::uint32_t pid) noexcept;

::rust::repr::PtrLen sapling$cxxbridge1$194$sapling_dogfooding_host(::sapling::BackingStore const &store, bool *return$) noexcept;

void sapling$cxxbridge1$194$sapling_backingstore_set_parent_hint(::sapling::BackingStore const &store, ::rust::Str parent_id) noexcept;

void sapling$cxxbridge1$194$sapling_flush_counters() noexcept;
} // extern "C"

::std::size_t BackingStore::layout::size() noexcept {
  return sapling$cxxbridge1$194$BackingStore$operator$sizeof();
}

::std::size_t BackingStore::layout::align() noexcept {
  return sapling$cxxbridge1$194$BackingStore$operator$alignof();
}

::rust::Box<::sapling::BackingStore> sapling_backingstore_new(::rust::Slice<char const> repository, ::rust::Slice<char const> mount, ::std::string const &walk_mode) {
  ::rust::MaybeUninit<::rust::Box<::sapling::BackingStore>> return$;
  ::rust::repr::PtrLen error$ = sapling$cxxbridge1$194$sapling_backingstore_new(repository, mount, walk_mode, &return$.value);
  if (error$.ptr) {
    throw ::rust::impl<::rust::Error>::error(error$);
  }
  return ::std::move(return$.value);
}

::rust::String sapling_backingstore_get_name(::sapling::BackingStore const &store) {
  ::rust::MaybeUninit<::rust::String> return$;
  ::rust::repr::PtrLen error$ = sapling$cxxbridge1$194$sapling_backingstore_get_name(store, &return$.value);
  if (error$.ptr) {
    throw ::rust::impl<::rust::Error>::error(error$);
  }
  return ::std::move(return$.value);
}

::std::array<::std::uint8_t, 20> sapling_backingstore_get_manifest(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> node) {
  ::rust::MaybeUninit<::std::array<::std::uint8_t, 20>> return$;
  ::rust::repr::PtrLen error$ = sapling$cxxbridge1$194$sapling_backingstore_get_manifest(store, node, &return$.value);
  if (error$.ptr) {
    throw ::rust::impl<::rust::Error>::error(error$);
  }
  return ::std::move(return$.value);
}

::sapling::GetTreeResult sapling_backingstore_get_tree(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> node, ::sapling::TreeBuilder &tree_builder, ::sapling::FetchMode fetch_mode) noexcept {
  ::rust::MaybeUninit<::sapling::GetTreeResult> return$;
  sapling$cxxbridge1$194$sapling_backingstore_get_tree(store, node, tree_builder, fetch_mode, &return$.value);
  return ::std::move(return$.value);
}

void sapling_backingstore_get_tree_batch(::sapling::BackingStore const &store, ::rust::Slice<::sapling::Request const> requests, ::sapling::FetchMode fetch_mode, ::facebook::eden::HgObjectIdFormat oid_format, bool case_sensitive, ::std::shared_ptr<::sapling::GetTreeBatchResolver> resolver) noexcept {
  ::rust::ManuallyDrop<::std::shared_ptr<::sapling::GetTreeBatchResolver>> resolver$(::std::move(resolver));
  sapling$cxxbridge1$194$sapling_backingstore_get_tree_batch(store, requests, fetch_mode, oid_format, case_sensitive, &resolver$.value);
}

::sapling::GetTreeAuxResult sapling_backingstore_get_tree_aux(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> node, ::sapling::FetchMode fetch_mode) noexcept {
  ::rust::MaybeUninit<::sapling::GetTreeAuxResult> return$;
  sapling$cxxbridge1$194$sapling_backingstore_get_tree_aux(store, node, fetch_mode, &return$.value);
  return ::std::move(return$.value);
}

void sapling_backingstore_get_tree_aux_batch(::sapling::BackingStore const &store, ::rust::Slice<::sapling::Request const> requests, ::sapling::FetchMode fetch_mode, ::std::shared_ptr<::sapling::GetTreeAuxBatchResolver> resolver) noexcept {
  ::rust::ManuallyDrop<::std::shared_ptr<::sapling::GetTreeAuxBatchResolver>> resolver$(::std::move(resolver));
  sapling$cxxbridge1$194$sapling_backingstore_get_tree_aux_batch(store, requests, fetch_mode, &resolver$.value);
}

::sapling::GetBlobResult sapling_backingstore_get_blob(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> node, ::sapling::FetchMode fetch_mode) noexcept {
  ::rust::MaybeUninit<::sapling::GetBlobResult> return$;
  sapling$cxxbridge1$194$sapling_backingstore_get_blob(store, node, fetch_mode, &return$.value);
  return ::std::move(return$.value);
}

void sapling_backingstore_get_blob_batch(::sapling::BackingStore const &store, ::rust::Slice<::sapling::Request const> requests, ::sapling::FetchMode fetch_mode, bool allow_ignore_result, ::std::shared_ptr<::sapling::GetBlobBatchResolver> resolver) noexcept {
  ::rust::ManuallyDrop<::std::shared_ptr<::sapling::GetBlobBatchResolver>> resolver$(::std::move(resolver));
  sapling$cxxbridge1$194$sapling_backingstore_get_blob_batch(store, requests, fetch_mode, allow_ignore_result, &resolver$.value);
}

::sapling::GetFileAuxResult sapling_backingstore_get_file_aux(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> node, ::sapling::FetchMode fetch_mode) noexcept {
  ::rust::MaybeUninit<::sapling::GetFileAuxResult> return$;
  sapling$cxxbridge1$194$sapling_backingstore_get_file_aux(store, node, fetch_mode, &return$.value);
  return ::std::move(return$.value);
}

void sapling_backingstore_get_file_aux_batch(::sapling::BackingStore const &store, ::rust::Slice<::sapling::Request const> requests, ::sapling::FetchMode fetch_mode, ::std::shared_ptr<::sapling::GetFileAuxBatchResolver> resolver) noexcept {
  ::rust::ManuallyDrop<::std::shared_ptr<::sapling::GetFileAuxBatchResolver>> resolver$(::std::move(resolver));
  sapling$cxxbridge1$194$sapling_backingstore_get_file_aux_batch(store, requests, fetch_mode, &resolver$.value);
}

void sapling_backingstore_flush(::sapling::BackingStore const &store) noexcept {
  sapling$cxxbridge1$194$sapling_backingstore_flush(store);
}

::sapling::GetGlobFilesResult sapling_backingstore_get_glob_files(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> commit_id, ::rust::Vec<::rust::String> suffixes, ::rust::Vec<::rust::String> prefixes) noexcept {
  ::rust::ManuallyDrop<::rust::Vec<::rust::String>> suffixes$(::std::move(suffixes));
  ::rust::ManuallyDrop<::rust::Vec<::rust::String>> prefixes$(::std::move(prefixes));
  ::rust::MaybeUninit<::sapling::GetGlobFilesResult> return$;
  sapling$cxxbridge1$194$sapling_backingstore_get_glob_files(store, commit_id, &suffixes$.value, &prefixes$.value, &return$.value);
  return ::std::move(return$.value);
}

void sapling_backingstore_witness_file_read(::sapling::BackingStore const &store, ::rust::Str path, bool local, ::std::uint32_t pid) noexcept {
  sapling$cxxbridge1$194$sapling_backingstore_witness_file_read(store, path, local, pid);
}

void sapling_backingstore_witness_dir_read(::sapling::BackingStore const &store, ::rust::Slice<::std::uint8_t const> path, ::std::size_t num_files, ::std::size_t num_dirs, bool local, ::std::uint32_t pid) noexcept {
  sapling$cxxbridge1$194$sapling_backingstore_witness_dir_read(store, path, num_files, num_dirs, local, pid);
}

bool sapling_dogfooding_host(::sapling::BackingStore const &store) {
  ::rust::MaybeUninit<bool> return$;
  ::rust::repr::PtrLen error$ = sapling$cxxbridge1$194$sapling_dogfooding_host(store, &return$.value);
  if (error$.ptr) {
    throw ::rust::impl<::rust::Error>::error(error$);
  }
  return ::std::move(return$.value);
}

void sapling_backingstore_set_parent_hint(::sapling::BackingStore const &store, ::rust::Str parent_id) noexcept {
  sapling$cxxbridge1$194$sapling_backingstore_set_parent_hint(store, parent_id);
}

void sapling_flush_counters() noexcept {
  sapling$cxxbridge1$194$sapling_flush_counters();
}
} // namespace sapling

extern "C" {
static_assert(::rust::detail::is_complete<::std::remove_extent<::sapling::SaplingBackingStoreError>::type>::value, "definition of `::sapling::SaplingBackingStoreError` is required");
static_assert(sizeof(::std::unique_ptr<::sapling::SaplingBackingStoreError>) == sizeof(void *), "");
static_assert(alignof(::std::unique_ptr<::sapling::SaplingBackingStoreError>) == alignof(void *), "");
void cxxbridge1$unique_ptr$sapling$SaplingBackingStoreError$null(::std::unique_ptr<::sapling::SaplingBackingStoreError> *ptr) noexcept {
  ::new (ptr) ::std::unique_ptr<::sapling::SaplingBackingStoreError>();
}
void cxxbridge1$unique_ptr$sapling$SaplingBackingStoreError$raw(::std::unique_ptr<::sapling::SaplingBackingStoreError> *ptr, ::std::unique_ptr<::sapling::SaplingBackingStoreError>::pointer raw) noexcept {
  ::new (ptr) ::std::unique_ptr<::sapling::SaplingBackingStoreError>(raw);
}
::std::unique_ptr<::sapling::SaplingBackingStoreError>::element_type const *cxxbridge1$unique_ptr$sapling$SaplingBackingStoreError$get(::std::unique_ptr<::sapling::SaplingBackingStoreError> const &ptr) noexcept {
  return ptr.get();
}
::std::unique_ptr<::sapling::SaplingBackingStoreError>::pointer cxxbridge1$unique_ptr$sapling$SaplingBackingStoreError$release(::std::unique_ptr<::sapling::SaplingBackingStoreError> &ptr) noexcept {
  return ptr.release();
}
void cxxbridge1$unique_ptr$sapling$SaplingBackingStoreError$drop(::std::unique_ptr<::sapling::SaplingBackingStoreError> *ptr) noexcept {
  ::rust::deleter_if<::rust::detail::is_complete<::sapling::SaplingBackingStoreError>::value>{}(ptr);
}

static_assert(sizeof(::std::shared_ptr<::sapling::GetTreeBatchResolver>) == 2 * sizeof(void *), "");
static_assert(alignof(::std::shared_ptr<::sapling::GetTreeBatchResolver>) == alignof(void *), "");
void cxxbridge1$shared_ptr$sapling$GetTreeBatchResolver$null(::std::shared_ptr<::sapling::GetTreeBatchResolver> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::GetTreeBatchResolver>();
}
bool cxxbridge1$shared_ptr$sapling$GetTreeBatchResolver$raw(::std::shared_ptr<::sapling::GetTreeBatchResolver> *ptr, ::std::shared_ptr<::sapling::GetTreeBatchResolver>::element_type *raw) noexcept {
  ::new (ptr) ::rust::shared_ptr_if_destructible<::sapling::GetTreeBatchResolver>(raw);
  return ::rust::is_destructible<::sapling::GetTreeBatchResolver>::value;
}
void cxxbridge1$shared_ptr$sapling$GetTreeBatchResolver$clone(::std::shared_ptr<::sapling::GetTreeBatchResolver> const &self, ::std::shared_ptr<::sapling::GetTreeBatchResolver> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::GetTreeBatchResolver>(self);
}
::std::shared_ptr<::sapling::GetTreeBatchResolver>::element_type const *cxxbridge1$shared_ptr$sapling$GetTreeBatchResolver$get(::std::shared_ptr<::sapling::GetTreeBatchResolver> const &self) noexcept {
  return self.get();
}
void cxxbridge1$shared_ptr$sapling$GetTreeBatchResolver$drop(::std::shared_ptr<::sapling::GetTreeBatchResolver> *self) noexcept {
  self->~shared_ptr();
}

static_assert(::rust::detail::is_complete<::std::remove_extent<::sapling::TreeBuilder>::type>::value, "definition of `::sapling::TreeBuilder` is required");
static_assert(sizeof(::std::unique_ptr<::sapling::TreeBuilder>) == sizeof(void *), "");
static_assert(alignof(::std::unique_ptr<::sapling::TreeBuilder>) == alignof(void *), "");
void cxxbridge1$unique_ptr$sapling$TreeBuilder$null(::std::unique_ptr<::sapling::TreeBuilder> *ptr) noexcept {
  ::new (ptr) ::std::unique_ptr<::sapling::TreeBuilder>();
}
void cxxbridge1$unique_ptr$sapling$TreeBuilder$raw(::std::unique_ptr<::sapling::TreeBuilder> *ptr, ::std::unique_ptr<::sapling::TreeBuilder>::pointer raw) noexcept {
  ::new (ptr) ::std::unique_ptr<::sapling::TreeBuilder>(raw);
}
::std::unique_ptr<::sapling::TreeBuilder>::element_type const *cxxbridge1$unique_ptr$sapling$TreeBuilder$get(::std::unique_ptr<::sapling::TreeBuilder> const &ptr) noexcept {
  return ptr.get();
}
::std::unique_ptr<::sapling::TreeBuilder>::pointer cxxbridge1$unique_ptr$sapling$TreeBuilder$release(::std::unique_ptr<::sapling::TreeBuilder> &ptr) noexcept {
  return ptr.release();
}
void cxxbridge1$unique_ptr$sapling$TreeBuilder$drop(::std::unique_ptr<::sapling::TreeBuilder> *ptr) noexcept {
  ::rust::deleter_if<::rust::detail::is_complete<::sapling::TreeBuilder>::value>{}(ptr);
}

static_assert(sizeof(::std::shared_ptr<::sapling::GetTreeAuxBatchResolver>) == 2 * sizeof(void *), "");
static_assert(alignof(::std::shared_ptr<::sapling::GetTreeAuxBatchResolver>) == alignof(void *), "");
void cxxbridge1$shared_ptr$sapling$GetTreeAuxBatchResolver$null(::std::shared_ptr<::sapling::GetTreeAuxBatchResolver> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::GetTreeAuxBatchResolver>();
}
bool cxxbridge1$shared_ptr$sapling$GetTreeAuxBatchResolver$raw(::std::shared_ptr<::sapling::GetTreeAuxBatchResolver> *ptr, ::std::shared_ptr<::sapling::GetTreeAuxBatchResolver>::element_type *raw) noexcept {
  ::new (ptr) ::rust::shared_ptr_if_destructible<::sapling::GetTreeAuxBatchResolver>(raw);
  return ::rust::is_destructible<::sapling::GetTreeAuxBatchResolver>::value;
}
void cxxbridge1$shared_ptr$sapling$GetTreeAuxBatchResolver$clone(::std::shared_ptr<::sapling::GetTreeAuxBatchResolver> const &self, ::std::shared_ptr<::sapling::GetTreeAuxBatchResolver> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::GetTreeAuxBatchResolver>(self);
}
::std::shared_ptr<::sapling::GetTreeAuxBatchResolver>::element_type const *cxxbridge1$shared_ptr$sapling$GetTreeAuxBatchResolver$get(::std::shared_ptr<::sapling::GetTreeAuxBatchResolver> const &self) noexcept {
  return self.get();
}
void cxxbridge1$shared_ptr$sapling$GetTreeAuxBatchResolver$drop(::std::shared_ptr<::sapling::GetTreeAuxBatchResolver> *self) noexcept {
  self->~shared_ptr();
}

static_assert(sizeof(::std::shared_ptr<::sapling::TreeAuxData>) == 2 * sizeof(void *), "");
static_assert(alignof(::std::shared_ptr<::sapling::TreeAuxData>) == alignof(void *), "");
void cxxbridge1$shared_ptr$sapling$TreeAuxData$null(::std::shared_ptr<::sapling::TreeAuxData> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::TreeAuxData>();
}
::sapling::TreeAuxData *cxxbridge1$shared_ptr$sapling$TreeAuxData$uninit(::std::shared_ptr<::sapling::TreeAuxData> *ptr) noexcept {
  ::sapling::TreeAuxData *uninit = reinterpret_cast<::sapling::TreeAuxData *>(new ::rust::MaybeUninit<::sapling::TreeAuxData>);
  ::new (ptr) ::std::shared_ptr<::sapling::TreeAuxData>(uninit);
  return uninit;
}
bool cxxbridge1$shared_ptr$sapling$TreeAuxData$raw(::std::shared_ptr<::sapling::TreeAuxData> *ptr, ::std::shared_ptr<::sapling::TreeAuxData>::element_type *raw) noexcept {
  ::new (ptr) ::rust::shared_ptr_if_destructible<::sapling::TreeAuxData>(raw);
  return ::rust::is_destructible<::sapling::TreeAuxData>::value;
}
void cxxbridge1$shared_ptr$sapling$TreeAuxData$clone(::std::shared_ptr<::sapling::TreeAuxData> const &self, ::std::shared_ptr<::sapling::TreeAuxData> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::TreeAuxData>(self);
}
::std::shared_ptr<::sapling::TreeAuxData>::element_type const *cxxbridge1$shared_ptr$sapling$TreeAuxData$get(::std::shared_ptr<::sapling::TreeAuxData> const &self) noexcept {
  return self.get();
}
void cxxbridge1$shared_ptr$sapling$TreeAuxData$drop(::std::shared_ptr<::sapling::TreeAuxData> *self) noexcept {
  self->~shared_ptr();
}

static_assert(sizeof(::std::shared_ptr<::sapling::GetBlobBatchResolver>) == 2 * sizeof(void *), "");
static_assert(alignof(::std::shared_ptr<::sapling::GetBlobBatchResolver>) == alignof(void *), "");
void cxxbridge1$shared_ptr$sapling$GetBlobBatchResolver$null(::std::shared_ptr<::sapling::GetBlobBatchResolver> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::GetBlobBatchResolver>();
}
bool cxxbridge1$shared_ptr$sapling$GetBlobBatchResolver$raw(::std::shared_ptr<::sapling::GetBlobBatchResolver> *ptr, ::std::shared_ptr<::sapling::GetBlobBatchResolver>::element_type *raw) noexcept {
  ::new (ptr) ::rust::shared_ptr_if_destructible<::sapling::GetBlobBatchResolver>(raw);
  return ::rust::is_destructible<::sapling::GetBlobBatchResolver>::value;
}
void cxxbridge1$shared_ptr$sapling$GetBlobBatchResolver$clone(::std::shared_ptr<::sapling::GetBlobBatchResolver> const &self, ::std::shared_ptr<::sapling::GetBlobBatchResolver> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::GetBlobBatchResolver>(self);
}
::std::shared_ptr<::sapling::GetBlobBatchResolver>::element_type const *cxxbridge1$shared_ptr$sapling$GetBlobBatchResolver$get(::std::shared_ptr<::sapling::GetBlobBatchResolver> const &self) noexcept {
  return self.get();
}
void cxxbridge1$shared_ptr$sapling$GetBlobBatchResolver$drop(::std::shared_ptr<::sapling::GetBlobBatchResolver> *self) noexcept {
  self->~shared_ptr();
}

static_assert(sizeof(::std::shared_ptr<::sapling::GetFileAuxBatchResolver>) == 2 * sizeof(void *), "");
static_assert(alignof(::std::shared_ptr<::sapling::GetFileAuxBatchResolver>) == alignof(void *), "");
void cxxbridge1$shared_ptr$sapling$GetFileAuxBatchResolver$null(::std::shared_ptr<::sapling::GetFileAuxBatchResolver> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::GetFileAuxBatchResolver>();
}
bool cxxbridge1$shared_ptr$sapling$GetFileAuxBatchResolver$raw(::std::shared_ptr<::sapling::GetFileAuxBatchResolver> *ptr, ::std::shared_ptr<::sapling::GetFileAuxBatchResolver>::element_type *raw) noexcept {
  ::new (ptr) ::rust::shared_ptr_if_destructible<::sapling::GetFileAuxBatchResolver>(raw);
  return ::rust::is_destructible<::sapling::GetFileAuxBatchResolver>::value;
}
void cxxbridge1$shared_ptr$sapling$GetFileAuxBatchResolver$clone(::std::shared_ptr<::sapling::GetFileAuxBatchResolver> const &self, ::std::shared_ptr<::sapling::GetFileAuxBatchResolver> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::GetFileAuxBatchResolver>(self);
}
::std::shared_ptr<::sapling::GetFileAuxBatchResolver>::element_type const *cxxbridge1$shared_ptr$sapling$GetFileAuxBatchResolver$get(::std::shared_ptr<::sapling::GetFileAuxBatchResolver> const &self) noexcept {
  return self.get();
}
void cxxbridge1$shared_ptr$sapling$GetFileAuxBatchResolver$drop(::std::shared_ptr<::sapling::GetFileAuxBatchResolver> *self) noexcept {
  self->~shared_ptr();
}

static_assert(sizeof(::std::shared_ptr<::sapling::FileAuxData>) == 2 * sizeof(void *), "");
static_assert(alignof(::std::shared_ptr<::sapling::FileAuxData>) == alignof(void *), "");
void cxxbridge1$shared_ptr$sapling$FileAuxData$null(::std::shared_ptr<::sapling::FileAuxData> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::FileAuxData>();
}
::sapling::FileAuxData *cxxbridge1$shared_ptr$sapling$FileAuxData$uninit(::std::shared_ptr<::sapling::FileAuxData> *ptr) noexcept {
  ::sapling::FileAuxData *uninit = reinterpret_cast<::sapling::FileAuxData *>(new ::rust::MaybeUninit<::sapling::FileAuxData>);
  ::new (ptr) ::std::shared_ptr<::sapling::FileAuxData>(uninit);
  return uninit;
}
bool cxxbridge1$shared_ptr$sapling$FileAuxData$raw(::std::shared_ptr<::sapling::FileAuxData> *ptr, ::std::shared_ptr<::sapling::FileAuxData>::element_type *raw) noexcept {
  ::new (ptr) ::rust::shared_ptr_if_destructible<::sapling::FileAuxData>(raw);
  return ::rust::is_destructible<::sapling::FileAuxData>::value;
}
void cxxbridge1$shared_ptr$sapling$FileAuxData$clone(::std::shared_ptr<::sapling::FileAuxData> const &self, ::std::shared_ptr<::sapling::FileAuxData> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::FileAuxData>(self);
}
::std::shared_ptr<::sapling::FileAuxData>::element_type const *cxxbridge1$shared_ptr$sapling$FileAuxData$get(::std::shared_ptr<::sapling::FileAuxData> const &self) noexcept {
  return self.get();
}
void cxxbridge1$shared_ptr$sapling$FileAuxData$drop(::std::shared_ptr<::sapling::FileAuxData> *self) noexcept {
  self->~shared_ptr();
}

static_assert(sizeof(::std::shared_ptr<::sapling::GlobFilesData>) == 2 * sizeof(void *), "");
static_assert(alignof(::std::shared_ptr<::sapling::GlobFilesData>) == alignof(void *), "");
void cxxbridge1$shared_ptr$sapling$GlobFilesData$null(::std::shared_ptr<::sapling::GlobFilesData> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::GlobFilesData>();
}
::sapling::GlobFilesData *cxxbridge1$shared_ptr$sapling$GlobFilesData$uninit(::std::shared_ptr<::sapling::GlobFilesData> *ptr) noexcept {
  ::sapling::GlobFilesData *uninit = reinterpret_cast<::sapling::GlobFilesData *>(new ::rust::MaybeUninit<::sapling::GlobFilesData>);
  ::new (ptr) ::std::shared_ptr<::sapling::GlobFilesData>(uninit);
  return uninit;
}
bool cxxbridge1$shared_ptr$sapling$GlobFilesData$raw(::std::shared_ptr<::sapling::GlobFilesData> *ptr, ::std::shared_ptr<::sapling::GlobFilesData>::element_type *raw) noexcept {
  ::new (ptr) ::rust::shared_ptr_if_destructible<::sapling::GlobFilesData>(raw);
  return ::rust::is_destructible<::sapling::GlobFilesData>::value;
}
void cxxbridge1$shared_ptr$sapling$GlobFilesData$clone(::std::shared_ptr<::sapling::GlobFilesData> const &self, ::std::shared_ptr<::sapling::GlobFilesData> *ptr) noexcept {
  ::new (ptr) ::std::shared_ptr<::sapling::GlobFilesData>(self);
}
::std::shared_ptr<::sapling::GlobFilesData>::element_type const *cxxbridge1$shared_ptr$sapling$GlobFilesData$get(::std::shared_ptr<::sapling::GlobFilesData> const &self) noexcept {
  return self.get();
}
void cxxbridge1$shared_ptr$sapling$GlobFilesData$drop(::std::shared_ptr<::sapling::GlobFilesData> *self) noexcept {
  self->~shared_ptr();
}

::sapling::BackingStore *cxxbridge1$box$sapling$BackingStore$alloc() noexcept;
void cxxbridge1$box$sapling$BackingStore$dealloc(::sapling::BackingStore *) noexcept;
void cxxbridge1$box$sapling$BackingStore$drop(::rust::Box<::sapling::BackingStore> *ptr) noexcept;
} // extern "C"

namespace rust {
inline namespace cxxbridge1 {
template <>
::sapling::BackingStore *Box<::sapling::BackingStore>::allocation::alloc() noexcept {
  return cxxbridge1$box$sapling$BackingStore$alloc();
}
template <>
void Box<::sapling::BackingStore>::allocation::dealloc(::sapling::BackingStore *ptr) noexcept {
  cxxbridge1$box$sapling$BackingStore$dealloc(ptr);
}
template <>
void Box<::sapling::BackingStore>::drop() noexcept {
  cxxbridge1$box$sapling$BackingStore$drop(this);
}
} // namespace cxxbridge1
} // namespace rust
