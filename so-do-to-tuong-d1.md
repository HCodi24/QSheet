# Phạm vi tô theo mã D1(200×650)

Dải tường ngang rộng **200 mm** nhận màu theo chiều cao **650 mm** trên toàn bộ chiều dài, từ đầu trái đến mép ngoài tại góc phải.

```text
                                                                  Nhánh đứng
                                                                 ┌───────────┐
                                                                 │           │
Đầu trái                                                         │           │
    ↓                                                            │           │
    ┌────────────┬──────────────────────────────┬────────────────┼───────────┤
    │████████████│██████████████████████████████│████████████████│███████████│ ← Mép ngoài
    │████████████│██████████████████████████████│████████████████│███████████│
    └────────────┴──────────────────────────────┴────────────────┼───────────┤
      Mảng trái             Ô giữa                 Mảng phải     │           │
                                                                 └───────────┘
                     D1(200×650) nằm ngang

    █  Phần nhận màu 650 mm từ mã D1
```

- Tô liền qua cả ba phần và phần giao ở góc phải trong bề ngang 200 mm. Màu dừng tại mép ngoài bên phải.
- Phần tường đứng phía trên và phần nhô phía dưới giao điểm nằm ngoài dải ngang của D1. Nếu mã đặt dọc, áp dụng cùng quy tắc theo dải đứng.

Sơ đồ minh họa phạm vi theo ảnh. Điểm dừng chính xác cần đối chiếu trên DWG gốc.

## Tô tiếp sang dải cùng hàng ngang có mã riêng

Từ dải `D1(200×650)` ở bên trái, tô tiếp **650 mm** lên phần tường nối cùng hàng ngang và cùng bề ngang 200 mm. Tới dải có mã riêng bên phải, màu theo chiều cao ghi trên mã đó. Nếu mã bên phải cũng là `200×650`, cả dải dùng một màu.

```text
    D1(200×650)            Tường nối cùng màu             Mã bên phải
    ┌────────────────────┬──────────────────────┬────────────────────────────┐
    │████████████████████│██████████████████████│▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓│
    │████████████████████│██████████████████████│▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓│
    └────────────────────┴──────────────────────┴────────────────────────────┘
    ─────────────────────────── Cùng hướng ngang ─────────────────────────────→

    █  Dải D1 và phần tường nối cùng nhận 650 mm
    ▓  Tường và ô mở thuộc mã bên phải
```

## Truyền chiều cao qua nhịp sàn

```text
D1 bên trái        Nhịp sàn          Tường phải 100       Tường phải 200
200×650            để trống          100×650              200×650
```

Hai đoạn bên phải nhận 650 mm nếu chưa có mã riêng và cùng dải với mã D1. Nhịp sàn đã nhận diện chỉ nối thông tin chiều cao. Hình tô vẫn giới hạn ở tường và ô cửa mà chế độ **Tô theo bề rộng** nhận diện. Hai đoạn tường giữ bề rộng thực tế nên `100×650` và `200×650` dùng màu riêng.
